//! AI advisor. Works with any OpenAI-compatible API (Gemini, OpenAI, Ollama, LM Studio).
//! When AI is not configured, rate-limited or failing, a rule-based answer is returned
//! and the response says so explicitly (`source: "rules"` + `note`).

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use anyhow::Context;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::aqi::Level;
use crate::config::AiConfig;

const SYSTEM_PROMPT: &str = include_str!("../prompts/advisor.md");
const DIGEST_PROMPT: &str = include_str!("../prompts/digest.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    General,
    Child,
    Sensitive,
    Sport,
    Elderly,
}

impl Profile {
    pub fn describe(self) -> &'static str {
        match self {
            Profile::General => "обычный взрослый человек",
            Profile::Child => "родитель, планирующий прогулку с маленьким ребёнком",
            Profile::Sensitive => "человек с астмой или болезнями сердца/лёгких",
            Profile::Sport => "человек, который хочет потренироваться или побегать на улице",
            Profile::Elderly => "пожилой человек",
        }
    }
}

/// Everything the advisor knows about the city right now. Built by the API layer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdviceContext {
    pub city: String,
    pub local_time_now: String,
    pub aqi_now: Option<f64>,
    pub level_now: Option<Level>,
    pub level_label: Option<String>,
    pub pm25_now: Option<f64>,
    pub pm10_now: Option<f64>,
    pub temperature_c: Option<f64>,
    pub wind_kmh: Option<f64>,
    pub aqi_change_24h: Option<f64>,
    pub pm25_avg_24h: Option<f64>,
    pub next_24h_aqi_min: Option<f64>,
    pub next_24h_aqi_max: Option<f64>,
    pub best_window_local: Option<String>,
    pub best_window_aqi: Option<f64>,
    pub who_daily_pm25_limit: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub text: String,
    pub source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub generated_at: String,
}

struct Llm {
    client: Client,
    cfg: AiConfig,
}

impl Llm {
    async fn complete(&self, system: &str, user: &str) -> anyhow::Result<String> {
        let url = format!(
            "{}/chat/completions",
            self.cfg.base_url.trim_end_matches('/')
        );
        let mut request = self.client.post(url).json(&json!({
            "model": self.cfg.model,
            "temperature": 0.4,
            "max_tokens": 700,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ]
        }));
        if let Some(key) = &self.cfg.api_key {
            request = request.bearer_auth(key);
        }
        let response = request.send().await.context("ИИ-сервис недоступен")?;
        let status = response.status();
        let payload: Value = response.json().await.context("ИИ вернул не JSON")?;
        anyhow::ensure!(
            status.is_success(),
            "ИИ ответил ошибкой {status}: {}",
            payload["error"]
        );
        let text = payload["choices"][0]["message"]["content"]
            .as_str()
            .map(clean_answer)
            .filter(|s| !s.is_empty())
            .context("ИИ вернул пустой ответ")?;
        Ok(text)
    }
}

/// Removes `<think>…</think>` blocks (Qwen3/DeepSeek) and Markdown bold.
pub fn clean_answer(raw: &str) -> String {
    let mut text = raw.to_owned();
    while let (Some(start), Some(end)) = (text.find("<think>"), text.find("</think>")) {
        if end < start {
            break;
        }
        text.replace_range(start..end + "</think>".len(), "");
    }
    text.replace("**", "").trim().to_owned()
}

pub struct Advisor {
    llm: Option<Llm>,
    max_per_minute: usize,
    recent: Mutex<VecDeque<Instant>>,
    cache: Mutex<HashMap<String, Advice>>,
}

impl Advisor {
    pub fn new(cfg: Option<AiConfig>, max_per_minute: usize) -> anyhow::Result<Self> {
        let llm = match cfg {
            Some(cfg) => Some(Llm {
                client: Client::builder()
                    .connect_timeout(Duration::from_secs(5))
                    .timeout(Duration::from_secs(90))
                    .build()?,
                cfg,
            }),
            None => None,
        };
        Ok(Self {
            llm,
            max_per_minute,
            recent: Mutex::new(VecDeque::new()),
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn model(&self) -> Option<&str> {
        self.llm.as_ref().map(|l| l.cfg.model.as_str())
    }

    async fn take_slot(&self) -> bool {
        let mut recent = self.recent.lock().await;
        let now = Instant::now();
        while recent
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
        {
            recent.pop_front();
        }
        if recent.len() >= self.max_per_minute {
            return false;
        }
        recent.push_back(now);
        true
    }

    /// `cache_key` is set for questionless requests: same city + profile + hour → same advice.
    pub async fn advise(
        &self,
        ctx: &AdviceContext,
        profile: Profile,
        question: Option<&str>,
        cache_key: Option<String>,
    ) -> Advice {
        if let Some(key) = &cache_key
            && let Some(hit) = self.cache.lock().await.get(key)
        {
            return hit.clone();
        }

        let Some(llm) = &self.llm else {
            let note = question.map(|_| {
                "ИИ не подключён — показан ответ по правилам без учёта вопроса.".to_owned()
            });
            return rules_advice(ctx, profile, note);
        };
        if !self.take_slot().await {
            return rules_advice(
                ctx,
                profile,
                Some("Слишком много запросов к ИИ — показан ответ по правилам.".into()),
            );
        }

        let question =
            question.unwrap_or("Что мне стоит знать о воздухе сейчас и в ближайшие сутки?");
        let user = format!(
            "PROFILE: {}\nDATA (местное время UTC+5, AQI по шкале США, PM в мкг/м³, ветер в км/ч):\n{}\n\nQUESTION: {}",
            profile.describe(),
            serde_json::to_string_pretty(ctx).unwrap_or_default(),
            question
        );
        match llm.complete(SYSTEM_PROMPT, &user).await {
            Ok(text) => {
                let advice = Advice {
                    text,
                    source: "ai",
                    model: Some(llm.cfg.model.clone()),
                    note: None,
                    generated_at: chrono::Utc::now().to_rfc3339(),
                };
                if let Some(key) = cache_key {
                    let mut cache = self.cache.lock().await;
                    if cache.len() > 500 {
                        cache.clear();
                    }
                    cache.insert(key, advice.clone());
                }
                advice
            }
            Err(e) => {
                tracing::warn!("AI request failed: {e:#}");
                rules_advice(
                    ctx,
                    profile,
                    Some(format!(
                        "ИИ временно недоступен ({e}) — показан ответ по правилам."
                    )),
                )
            }
        }
    }
}

impl Advisor {
    /// Country-wide summary for the home page. Cached per hour by the caller-provided key.
    pub async fn digest(&self, data_json: &str, rules_text: String, cache_key: String) -> Advice {
        if let Some(hit) = self.cache.lock().await.get(&cache_key) {
            return hit.clone();
        }
        let rules = |note: Option<String>| Advice {
            text: rules_text.clone(),
            source: "rules",
            model: None,
            note,
            generated_at: chrono::Utc::now().to_rfc3339(),
        };
        let Some(llm) = &self.llm else {
            return rules(None);
        };
        if !self.take_slot().await {
            return rules(Some(
                "Слишком много запросов к ИИ — сводка по правилам.".into(),
            ));
        }
        match llm
            .complete(DIGEST_PROMPT, &format!("DATA:\n{data_json}"))
            .await
        {
            Ok(text) => {
                let advice = Advice {
                    text,
                    source: "ai",
                    model: Some(llm.cfg.model.clone()),
                    note: None,
                    generated_at: chrono::Utc::now().to_rfc3339(),
                };
                self.cache.lock().await.insert(cache_key, advice.clone());
                advice
            }
            Err(e) => {
                tracing::warn!("AI digest failed: {e:#}");
                rules(Some("ИИ временно недоступен — сводка по правилам.".into()))
            }
        }
    }
}

pub fn rules_advice(ctx: &AdviceContext, profile: Profile, note: Option<String>) -> Advice {
    let mut lines: Vec<String> = Vec::new();
    match (ctx.aqi_now, ctx.level_now) {
        (Some(aqi), Some(level)) => {
            lines.push(format!(
                "Сейчас в городе {}: AQI {:.0} — «{}».",
                ctx.city,
                aqi,
                level.label()
            ));
            lines.push(general_line(level).to_owned());
            lines.push(profile_line(profile, level).to_owned());
            if matches!(
                level,
                Level::Sensitive | Level::Unhealthy | Level::VeryUnhealthy | Level::Hazardous
            ) && ctx.wind_kmh.is_some_and(|w| w < 6.0)
            {
                lines.push("Ветра почти нет — смог может держаться несколько часов. Проветривайте коротко.".into());
            }
        }
        _ => lines.push(format!("Для города {} пока нет свежих данных.", ctx.city)),
    }
    if let (Some(window), Some(aqi)) = (&ctx.best_window_local, ctx.best_window_aqi) {
        lines.push(format!(
            "Лучшее время для улицы в ближайшие сутки: {window} (AQI ≈ {aqi:.0})."
        ));
    }
    Advice {
        text: lines
            .into_iter()
            .map(|l| format!("• {l}"))
            .collect::<Vec<_>>()
            .join("\n"),
        source: "rules",
        model: None,
        note,
        generated_at: chrono::Utc::now().to_rfc3339(),
    }
}

fn general_line(level: Level) -> &'static str {
    match level {
        Level::Good => "Воздух чистый — можно спокойно гулять и проветривать квартиру.",
        Level::Moderate => "Воздух приемлемый. Большинству людей ограничения не нужны.",
        Level::Sensitive => {
            "Детям, пожилым и людям с астмой стоит сократить долгие нагрузки на улице."
        }
        Level::Unhealthy => {
            "Воздух вредный для всех. Сократите время на улице и не проветривайте надолго."
        }
        Level::VeryUnhealthy => {
            "Очень плохой воздух. Лучше остаться в помещении; на улице — респиратор FFP2/N95."
        }
        Level::Hazardous => {
            "Опасный уровень загрязнения. Избегайте выхода на улицу, закройте окна."
        }
    }
}

fn profile_line(profile: Profile, level: Level) -> &'static str {
    use Level::*;
    match (profile, level) {
        (Profile::General, Good) => "Отличное время для прогулки.",
        (Profile::General, Moderate) => "Прогулки — без ограничений.",
        (Profile::General, Sensitive) => {
            "Короткие прогулки — нормально, долгие нагрузки лучше перенести."
        }
        (Profile::General, _) => "Выходите только по делу.",

        (Profile::Child, Good) => "С ребёнком можно гулять сколько угодно.",
        (Profile::Child, Moderate) => "Прогулка с ребёнком — ок, но без многочасовых активных игр.",
        (Profile::Child, Sensitive) => {
            "Сократите прогулку с ребёнком до 30–40 минут и держитесь подальше от дорог."
        }
        (Profile::Child, Unhealthy) => "Сегодня лучше поиграть дома или в торговом центре.",
        (Profile::Child, _) => "Ребёнку лучше остаться дома.",

        (Profile::Sensitive, Good) => {
            "Ограничений нет, но, как обычно, держите при себе свои лекарства."
        }
        (Profile::Sensitive, Moderate) => {
            "Следите за самочувствием; при кашле или одышке вернитесь в помещение."
        }
        (Profile::Sensitive, _) => {
            "Сведите время на улице к минимуму. При ухудшении самочувствия обратитесь к врачу."
        }

        (Profile::Sport, Good) => "Идеальные условия для тренировки на улице.",
        (Profile::Sport, Moderate) => {
            "Тренироваться можно; интенсивную часть лучше сделать в лучшее окно."
        }
        (Profile::Sport, Sensitive) => {
            "Замените интенсивную тренировку лёгкой или перенесите её в зал."
        }
        (Profile::Sport, _) => "Тренировка — только в помещении.",

        (Profile::Elderly, Good) => "Можно гулять без ограничений.",
        (Profile::Elderly, Moderate) => "Прогулка — ок, но без долгих нагрузок.",
        (Profile::Elderly, _) => {
            "Сократите прогулку и избегайте вечерних часов, когда смог сильнее."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(aqi: Option<f64>) -> AdviceContext {
        AdviceContext {
            city: "Караганда".into(),
            local_time_now: "21:00".into(),
            aqi_now: aqi,
            level_now: aqi.map(Level::from_aqi),
            level_label: None,
            pm25_now: Some(60.0),
            pm10_now: None,
            temperature_c: Some(-20.0),
            wind_kmh: Some(2.0),
            aqi_change_24h: None,
            pm25_avg_24h: None,
            next_24h_aqi_min: None,
            next_24h_aqi_max: None,
            best_window_local: Some("14:00–16:00".into()),
            best_window_aqi: Some(80.0),
            who_daily_pm25_limit: 15.0,
        }
    }

    #[test]
    fn rules_mention_level_profile_and_window() {
        let a = rules_advice(&ctx(Some(160.0)), Profile::Child, None);
        assert_eq!(a.source, "rules");
        assert!(a.text.contains("AQI 160"));
        assert!(a.text.contains("поиграть дома"));
        assert!(a.text.contains("14:00–16:00"));
        assert!(a.text.contains("Ветра почти нет"));
    }

    #[test]
    fn rules_without_data() {
        let a = rules_advice(&ctx(None), Profile::General, None);
        assert!(a.text.contains("нет свежих данных"));
    }

    #[test]
    fn strips_think_blocks() {
        assert_eq!(
            clean_answer("<think>hmm</think>\n**Совет**: гуляйте"),
            "Совет: гуляйте"
        );
    }

    #[tokio::test]
    async fn without_ai_returns_rules_and_explains_question() {
        let advisor = Advisor::new(None, 5).unwrap();
        let a = advisor
            .advise(
                &ctx(Some(40.0)),
                Profile::Sport,
                Some("Можно бегать?"),
                None,
            )
            .await;
        assert_eq!(a.source, "rules");
        assert!(a.note.unwrap().contains("не подключён"));
    }
}
