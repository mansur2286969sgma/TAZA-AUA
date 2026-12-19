//! Minimal Prometheus metrics (text exposition format, no extra dependencies).
//!
//! Counters live in one process-wide registry; gauges that come from the database
//! (data age, AQI per city, subscriptions) are computed when `/api/metrics` is scraped.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use axum::extract::{MatchedPath, Request};
use axum::middleware::Next;
use axum::response::Response;

pub static METRICS: LazyLock<Registry> = LazyLock::new(Registry::default);
pub static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

#[derive(Default)]
struct Http {
    count: u64,
    seconds: f64,
}

#[derive(Default)]
pub struct Registry {
    /// (route, method, status class) → requests and total duration
    http: Mutex<BTreeMap<(String, String, String), Http>>,
    /// (name, label value) → count
    counters: Mutex<BTreeMap<(&'static str, String), u64>>,
    last_collect_success: Mutex<Option<f64>>,
}

impl Registry {
    pub fn inc(&self, name: &'static str, label: impl Into<String>) {
        *self
            .counters
            .lock()
            .unwrap()
            .entry((name, label.into()))
            .or_default() += 1;
    }

    pub fn collect_succeeded(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or_default();
        *self.last_collect_success.lock().unwrap() = Some(now);
    }

    fn observe_http(&self, route: String, method: String, status: u16, seconds: f64) {
        let class = format!("{}xx", status / 100);
        let mut http = self.http.lock().unwrap();
        let entry = http.entry((route, method, class)).or_default();
        entry.count += 1;
        entry.seconds += seconds;
    }

    /// Renders everything that lives in memory; `extra` appends database-derived gauges.
    pub fn render(&self, extra: &str) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "# HELP taza_aua_build_info Build information.");
        let _ = writeln!(out, "# TYPE taza_aua_build_info gauge");
        let _ = writeln!(
            out,
            "taza_aua_build_info{{version=\"{}\"}} 1",
            env!("CARGO_PKG_VERSION")
        );
        let _ = writeln!(
            out,
            "# HELP taza_aua_uptime_seconds Seconds since the backend started."
        );
        let _ = writeln!(out, "# TYPE taza_aua_uptime_seconds gauge");
        let _ = writeln!(
            out,
            "taza_aua_uptime_seconds {:.0}",
            STARTED.elapsed().as_secs_f64()
        );

        let http = self.http.lock().unwrap();
        let _ = writeln!(
            out,
            "# HELP taza_aua_http_requests_total HTTP requests by route, method and status class."
        );
        let _ = writeln!(out, "# TYPE taza_aua_http_requests_total counter");
        for ((route, method, status), h) in http.iter() {
            let _ = writeln!(
                out,
                "taza_aua_http_requests_total{{route=\"{route}\",method=\"{method}\",status=\"{status}\"}} {}",
                h.count
            );
        }
        let _ = writeln!(
            out,
            "# HELP taza_aua_http_request_duration_seconds_sum Total time spent answering, by route."
        );
        let _ = writeln!(
            out,
            "# TYPE taza_aua_http_request_duration_seconds_sum counter"
        );
        for ((route, method, status), h) in http.iter() {
            let _ = writeln!(
                out,
                "taza_aua_http_request_duration_seconds_sum{{route=\"{route}\",method=\"{method}\",status=\"{status}\"}} {:.6}",
                h.seconds
            );
        }
        drop(http);

        let counters = self.counters.lock().unwrap();
        let mut last_name = "";
        for ((name, label), value) in counters.iter() {
            if *name != last_name {
                let _ = writeln!(out, "# TYPE {name} counter");
                last_name = name;
            }
            let _ = writeln!(out, "{name}{{result=\"{label}\"}} {value}");
        }
        drop(counters);

        if let Some(ts) = *self.last_collect_success.lock().unwrap() {
            let _ = writeln!(
                out,
                "# HELP taza_aua_collector_last_success_timestamp_seconds Unix time of the last run that updated at least one city."
            );
            let _ = writeln!(
                out,
                "# TYPE taza_aua_collector_last_success_timestamp_seconds gauge"
            );
            let _ = writeln!(
                out,
                "taza_aua_collector_last_success_timestamp_seconds {ts:.0}"
            );
        }
        out.push_str(extra);
        out
    }
}

/// Axum middleware: counts requests and their duration per matched route (not per raw URL,
/// so `/api/cities/karaganda` and `/api/cities/almaty` share one series).
pub async fn track(request: Request, next: Next) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_else(|| "unmatched".into());
    let method = request.method().to_string();
    let started = Instant::now();
    let response = next.run(request).await;
    METRICS.observe_http(
        route,
        method,
        response.status().as_u16(),
        started.elapsed().as_secs_f64(),
    );
    response
}

/// Escapes a Prometheus label value.
pub fn label(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_prometheus_text() {
        let registry = Registry::default();
        registry.inc("taza_aua_ai_requests_total", "ai");
        registry.inc("taza_aua_ai_requests_total", "ai");
        registry.inc("taza_aua_ai_requests_total", "rules");
        registry.observe_http("/api/cities/{slug}".into(), "GET".into(), 200, 0.25);
        registry.observe_http("/api/cities/{slug}".into(), "GET".into(), 404, 0.01);
        let text = registry.render("taza_aua_extra 1\n");
        assert!(text.contains("taza_aua_build_info{version=\""));
        assert!(text.contains("taza_aua_ai_requests_total{result=\"ai\"} 2"));
        assert!(text.contains("taza_aua_ai_requests_total{result=\"rules\"} 1"));
        assert!(text.contains(
            "taza_aua_http_requests_total{route=\"/api/cities/{slug}\",method=\"GET\",status=\"2xx\"} 1"
        ));
        assert!(text.contains("status=\"4xx\"} 1"));
        assert!(text.ends_with("taza_aua_extra 1\n"));
        assert_eq!(
            text.matches("# TYPE taza_aua_ai_requests_total counter")
                .count(),
            1
        );
    }

    #[test]
    fn escapes_labels() {
        assert_eq!(label("a\"b\\c"), "a\\\"b\\\\c");
    }
}
