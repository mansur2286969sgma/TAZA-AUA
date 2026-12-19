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
use crate::lang::Lang;

/// Prometheus counter: AI requests by outcome.
const AI_METRIC: &str = "taza_aua_ai_requests_total";
const SYSTEM_PROMPT: &str = include_str!("../prompts/advisor.md");
const DIGEST_PROMPT: &str = include_str!("../prompts/digest.md");
pub const WEEKLY_PROMPT: &str = include_str!("../prompts/weekly.md");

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
    #[serde(skip)]
    pub lang: Lang,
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

impl Advice {
    /// A rule-based text without a note.
    pub fn rules(text: String) -> Self {
        Self {
            text,
            source: "rules",
            model: None,
            note: None,
            generated_at: chrono::Utc::now().to_rfc3339(),
        }
    }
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

/// Default AI requests per client per minute (questions and profile switches; cached answers are free).
/// Not too low: many people share one address (university networks, mobile carriers' NAT).
pub const DEFAULT_MAX_PER_CLIENT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limited {
    Client,
    Global,
}

pub struct Advisor {
    llm: Option<Llm>,
    max_per_minute: usize,
    recent: Mutex<VecDeque<Instant>>,
    /// Per-client limit so one visitor cannot burn the whole API quota.
    max_per_client: usize,
    per_client: Mutex<HashMap<String, VecDeque<Instant>>>,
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
            max_per_client: DEFAULT_MAX_PER_CLIENT,
            per_client: Mutex::new(HashMap::new()),
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn model(&self) -> Option<&str> {
        self.llm.as_ref().map(|l| l.cfg.model.as_str())
    }

    pub fn with_client_limit(mut self, max_per_client: usize) -> Self {
        self.max_per_client = max_per_client.max(1);
        self
    }

    /// Takes a slot from the per-client and the global one-minute windows (both must have room).
    async fn take_slot(&self, client: Option<&str>) -> Result<(), Limited> {
        fn prune(window: &mut VecDeque<Instant>, now: Instant) {
            while window
                .front()
                .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
            {
                window.pop_front();
            }
        }
        let now = Instant::now();
        let mut per_client = self.per_client.lock().await;
        if let Some(client) = client {
            let window = per_client.entry(client.to_owned()).or_default();
            prune(window, now);
            if window.len() >= self.max_per_client {
                return Err(Limited::Client);
            }
        }
        let mut recent = self.recent.lock().await;
        prune(&mut recent, now);
        if recent.len() >= self.max_per_minute {
            return Err(Limited::Global);
        }
        recent.push_back(now);
        if let Some(client) = client {
            per_client
                .entry(client.to_owned())
                .or_default()
                .push_back(now);
        }
        if per_client.len() > 10_000 {
            per_client.retain(|_, w| {
                prune(w, now);
                !w.is_empty()
            });
        }
        Ok(())
    }

    pub async fn advise(
        &self,
        ctx: &AdviceContext,
        profile: Profile,
        question: Option<&str>,
        cache_key: Option<String>,
        client: Option<&str>,
    ) -> Advice {
        if let Some(key) = &cache_key
            && let Some(hit) = self.cache.lock().await.get(key)
        {
            crate::metrics::METRICS.inc(AI_METRIC, "cached");
            return hit.clone();
        }

        let Some(llm) = &self.llm else {
            let note = question.map(|_| {
                ctx.lang
                    .pick(
                        "ИИ не подключён — показан ответ по правилам без учёта вопроса.",
                        "AI is not connected — showing a rule-based answer that ignores the question.",
                    )
                    .to_owned()
            });
            crate::metrics::METRICS.inc(AI_METRIC, "rules_ai_off");
            return rules_advice(ctx, profile, note);
        };
        if let Err(limit) = self.take_slot(client).await {
            let note = match limit {
                Limited::Client => ctx.lang.pick3(
                    "Слишком много вопросов подряд — подождите минуту. Пока ответ по правилам.",
                    "Too many questions in a row — wait a minute. Rule-based answer for now.",
                    "Қатарынан тым көп сұрақ — бір минут күтіңіз. Әзірге ережелер бойынша жауап.",
                ),
                Limited::Global => ctx.lang.pick3(
                    "Слишком много запросов к ИИ — показан ответ по правилам.",
                    "Too many AI requests — showing a rule-based answer.",
                    "ЖИ-ге сұраныс тым көп — ережелер бойынша жауап берілді.",
                ),
            };
            crate::metrics::METRICS.inc(AI_METRIC, "rate_limited");
            return rules_advice(ctx, profile, Some(note.into()));
        }

        let question =
            question.unwrap_or("Что мне стоит знать о воздухе сейчас и в ближайшие сутки?");
        let language = ctx.lang.pick3(
            "LANGUAGE: русский",
            "LANGUAGE: English — answer ONLY in English, ignore the Russian-language rule above.",
            "LANGUAGE: қазақ тілі — answer ONLY in Kazakh (Cyrillic script), ignore the Russian-language rule above.",
        );
        let user = format!(
            "{language}\nPROFILE: {}\nDATA (местное время UTC+5, AQI по шкале США, PM в мкг/м³, ветер в км/ч):\n{}\n\nQUESTION: {}",
            profile.describe(),
            serde_json::to_string_pretty(ctx).unwrap_or_default(),
            question
        );
        match llm.complete(SYSTEM_PROMPT, &user).await {
            Ok(text) => {
                crate::metrics::METRICS.inc(AI_METRIC, "ai");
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
                crate::metrics::METRICS.inc(AI_METRIC, "error");
                tracing::warn!("AI request failed: {e:#}");
                rules_advice(
                    ctx,
                    profile,
                    Some(match ctx.lang {
                        Lang::Ru => {
                            format!("ИИ временно недоступен ({e}) — показан ответ по правилам.")
                        }
                        Lang::En => format!(
                            "AI is temporarily unavailable ({e}) — showing a rule-based answer."
                        ),
                        Lang::Kk => format!(
                            "ЖИ уақытша қолжетімсіз ({e}) — ережелер бойынша жауап берілді."
                        ),
                    }),
                )
            }
        }
    }
}

impl Advisor {
    /// Country-wide summary for the home page. Cached per hour by the caller-provided key.
    pub async fn digest(
        &self,
        data_json: &str,
        rules_text: String,
        cache_key: String,
        lang: Lang,
    ) -> Advice {
        self.summarize(DIGEST_PROMPT, data_json, rules_text, cache_key, lang)
            .await
    }

    /// AI-written text from structured data (country digest, weekly report), cached by `cache_key`,
    /// with a rule-based text as the fallback.
    pub async fn summarize(
        &self,
        system_prompt: &str,
        data_json: &str,
        rules_text: String,
        cache_key: String,
        lang: Lang,
    ) -> Advice {
        if let Some(hit) = self.cache.lock().await.get(&cache_key) {
            crate::metrics::METRICS.inc(AI_METRIC, "cached");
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
            crate::metrics::METRICS.inc(AI_METRIC, "rules_ai_off");
            return rules(None);
        };
        if self.take_slot(None).await.is_err() {
            crate::metrics::METRICS.inc(AI_METRIC, "rate_limited");
            return rules(Some(
                lang.pick3(
                    "Слишком много запросов к ИИ — сводка по правилам.",
                    "Too many AI requests — rule-based summary.",
                    "ЖИ-ге сұраныс тым көп — шолу ережелер бойынша.",
                )
                .into(),
            ));
        }
        match llm
            .complete(
                system_prompt,
                &format!(
                    "{}\nDATA:\n{data_json}",
                    lang.pick3(
                        "LANGUAGE: русский",
                        "LANGUAGE: English — write ONLY in English, ignore the Russian-language rule above.",
                        "LANGUAGE: қазақ тілі — write ONLY in Kazakh (Cyrillic script), ignore the Russian-language rule above."
                    )
                ),
            )
            .await
        {
            Ok(text) => {
                crate::metrics::METRICS.inc(AI_METRIC, "ai");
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
                crate::metrics::METRICS.inc(AI_METRIC, "error");
                tracing::warn!("AI digest failed: {e:#}");
                rules(Some(
                    lang.pick3(
                        "ИИ временно недоступен — сводка по правилам.",
                        "AI is temporarily unavailable — rule-based summary.",
                        "ЖИ уақытша қолжетімсіз — шолу ережелер бойынша.",
                    )
                    .into(),
                ))
            }
        }
    }
}

pub fn rules_advice(ctx: &AdviceContext, profile: Profile, note: Option<String>) -> Advice {
    let lang = ctx.lang;
    let mut lines: Vec<String> = Vec::new();
    match (ctx.aqi_now, ctx.level_now) {
        (Some(aqi), Some(level)) => {
            let label = level.label_in(lang);
            lines.push(match lang {
                Lang::Ru => format!("Сейчас в городе {}: AQI {aqi:.0} — «{label}».", ctx.city),
                Lang::En => format!("Right now in {}: AQI {aqi:.0} — “{label}”.", ctx.city),
                Lang::Kk => format!("{} қаласында қазір: AQI {aqi:.0} — «{label}».", ctx.city),
            });
            lines.push(general_line(level, lang).to_owned());
            lines.push(profile_line(profile, level, lang).to_owned());
            if matches!(
                level,
                Level::Sensitive | Level::Unhealthy | Level::VeryUnhealthy | Level::Hazardous
            ) && ctx.wind_kmh.is_some_and(|w| w < 6.0)
            {
                lines.push(
                    lang.pick3(
                        "Ветра почти нет — смог может держаться несколько часов. Проветривайте коротко.",
                        "There is almost no wind — smog may last for hours. Air out rooms only briefly.",
                        "Жел жоқтың қасы — түтін бірнеше сағатқа созылуы мүмкін. Бөлмені қысқа уақыт желдетіңіз.",
                    )
                    .into(),
                );
            }
        }
        _ => lines.push(match lang {
            Lang::Ru => format!("Для города {} пока нет свежих данных.", ctx.city),
            Lang::En => format!("No fresh data for {} yet.", ctx.city),
            Lang::Kk => format!("{} қаласы бойынша әзірге жаңа деректер жоқ.", ctx.city),
        }),
    }
    if let (Some(window), Some(aqi)) = (&ctx.best_window_local, ctx.best_window_aqi) {
        lines.push(match lang {
            Lang::Ru => {
                format!("Лучшее время для улицы в ближайшие сутки: {window} (AQI ≈ {aqi:.0}).")
            }
            Lang::En => {
                format!("Best time to be outside in the next 24 hours: {window} (AQI ≈ {aqi:.0}).")
            }
            Lang::Kk => format!(
                "Алдағы тәулікте далаға шығуға ең қолайлы уақыт: {window} (AQI ≈ {aqi:.0})."
            ),
        });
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

fn general_line(level: Level, lang: Lang) -> &'static str {
    match level {
        Level::Good => lang.pick3(
            "Воздух чистый — можно спокойно гулять и проветривать квартиру.",
            "The air is clean — enjoy walks and air out your home.",
            "Ауа таза — еркін серуендеп, үйді желдетуге болады.",
        ),
        Level::Moderate => lang.pick3(
            "Воздух приемлемый. Большинству людей ограничения не нужны.",
            "Air quality is acceptable. Most people need no restrictions.",
            "Ауа сапасы қолайлы. Көпшілікке шектеу қажет емес.",
        ),
        Level::Sensitive => lang.pick3(
            "Детям, пожилым и людям с астмой стоит сократить долгие нагрузки на улице.",
            "Children, older adults and people with asthma should limit long outdoor exertion.",
            "Балаларға, қарттарға және демікпесі бар адамдарға далада ұзақ күш жұмсауды азайтқан жөн.",
        ),
        Level::Unhealthy => lang.pick3(
            "Воздух вредный для всех. Сократите время на улице и не проветривайте надолго.",
            "The air is unhealthy for everyone. Spend less time outside and keep windows closed.",
            "Ауа барлығына зиянды. Далада аз болыңыз, терезені ұзақ ашпаңыз.",
        ),
        Level::VeryUnhealthy => lang.pick3(
            "Очень плохой воздух. Лучше остаться в помещении; на улице — респиратор FFP2/N95.",
            "Very poor air. Stay indoors if you can; wear an FFP2/N95 respirator outside.",
            "Ауа өте ластанған. Мүмкіндігінше үйде болыңыз; далада FFP2/N95 респираторын киіңіз.",
        ),
        Level::Hazardous => lang.pick3(
            "Опасный уровень загрязнения. Избегайте выхода на улицу, закройте окна.",
            "Hazardous pollution. Avoid going outside and keep windows shut.",
            "Ластану деңгейі қауіпті. Далаға шықпаңыз, терезелерді жабық ұстаңыз.",
        ),
    }
}

fn profile_line(profile: Profile, level: Level, lang: Lang) -> &'static str {
    use Level::*;
    let (ru, en, kk) = match (profile, level) {
        (Profile::General, Good) => (
            "Отличное время для прогулки.",
            "A great time for a walk.",
            "Серуендеуге тамаша уақыт.",
        ),
        (Profile::General, Moderate) => (
            "Прогулки — без ограничений.",
            "Walks are fine without limits.",
            "Серуендеуге шектеу жоқ.",
        ),
        (Profile::General, Sensitive) => (
            "Короткие прогулки — нормально, долгие нагрузки лучше перенести.",
            "Short walks are fine; postpone long exertion.",
            "Қысқа серуен — қалыпты, ұзақ күш жұмсауды кейінге қалдырыңыз.",
        ),
        (Profile::General, _) => (
            "Выходите только по делу.",
            "Go out only when necessary.",
            "Далаға тек қажет болса ғана шығыңыз.",
        ),

        (Profile::Child, Good) => (
            "С ребёнком можно гулять сколько угодно.",
            "Play outside with your child as long as you like.",
            "Баламен қалағаныңызша серуендей беріңіз.",
        ),
        (Profile::Child, Moderate) => (
            "Прогулка с ребёнком — ок, но без многочасовых активных игр.",
            "A walk with your child is fine, but avoid hours of active play.",
            "Баламен серуендеуге болады, бірақ сағаттап белсенді ойнамаңыз.",
        ),
        (Profile::Child, Sensitive) => (
            "Сократите прогулку с ребёнком до 30–40 минут и держитесь подальше от дорог.",
            "Keep walks with your child to 30–40 minutes and stay away from busy roads.",
            "Баламен серуенді 30–40 минутқа дейін қысқартып, үлкен жолдардан алыс болыңыз.",
        ),
        (Profile::Child, Unhealthy) => (
            "Сегодня лучше поиграть дома или в торговом центре.",
            "Better to play at home or in a mall today.",
            "Бүгін үйде немесе сауда орталығында ойнаған дұрыс.",
        ),
        (Profile::Child, _) => (
            "Ребёнку лучше остаться дома.",
            "Your child should stay indoors.",
            "Балаға үйде қалған жөн.",
        ),

        (Profile::Sensitive, Good) => (
            "Ограничений нет, но, как обычно, держите при себе свои лекарства.",
            "No restrictions, but keep your usual medication with you.",
            "Шектеу жоқ, бірақ әдеттегідей дәрілеріңізді өзіңізбен алып жүріңіз.",
        ),
        (Profile::Sensitive, Moderate) => (
            "Следите за самочувствием; при кашле или одышке вернитесь в помещение.",
            "Watch how you feel; go back inside if you start coughing or feel short of breath.",
            "Өзіңізді бақылаңыз; жөтел немесе ентігу басталса, үйге қайтыңыз.",
        ),
        (Profile::Sensitive, _) => (
            "Сведите время на улице к минимуму. При ухудшении самочувствия обратитесь к врачу.",
            "Keep time outdoors to a minimum. See a doctor if you feel worse.",
            "Далада болуды барынша азайтыңыз. Жағдайыңыз нашарласа, дәрігерге қаралыңыз.",
        ),

        (Profile::Sport, Good) => (
            "Идеальные условия для тренировки на улице.",
            "Perfect conditions for an outdoor workout.",
            "Далада жаттығуға тамаша жағдай.",
        ),
        (Profile::Sport, Moderate) => (
            "Тренироваться можно; интенсивную часть лучше сделать в лучшее окно.",
            "You can train; do the intense part during the best time window.",
            "Жаттығуға болады; қарқынды бөлігін ең қолайлы уақытта жасаңыз.",
        ),
        (Profile::Sport, Sensitive) => (
            "Замените интенсивную тренировку лёгкой или перенесите её в зал.",
            "Swap the hard workout for an easy one or move it to the gym.",
            "Қарқынды жаттығуды жеңілімен алмастырыңыз немесе залға көшіріңіз.",
        ),
        (Profile::Sport, _) => (
            "Тренировка — только в помещении.",
            "Train indoors only.",
            "Жаттығуды тек жабық жерде жасаңыз.",
        ),

        (Profile::Elderly, Good) => (
            "Можно гулять без ограничений.",
            "Walk without restrictions.",
            "Шектеусіз серуендеуге болады.",
        ),
        (Profile::Elderly, Moderate) => (
            "Прогулка — ок, но без долгих нагрузок.",
            "A walk is fine, but avoid long exertion.",
            "Серуендеуге болады, бірақ ұзақ күш жұмсамаңыз.",
        ),
        (Profile::Elderly, _) => (
            "Сократите прогулку и избегайте вечерних часов, когда смог сильнее.",
            "Shorten your walk and avoid the evening, when smog is worse.",
            "Серуенді қысқартып, түтін күшейетін кешкі уақыттан аулақ болыңыз.",
        ),
    };
    lang.pick3(ru, en, kk)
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
            lang: Lang::Ru,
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
    fn rules_in_english() {
        let mut c = ctx(Some(160.0));
        c.lang = Lang::En;
        c.city = "Karaganda".into();
        let a = rules_advice(&c, Profile::Sport, None);
        assert!(
            a.text.contains("Right now in Karaganda: AQI 160"),
            "{}",
            a.text
        );
        assert!(a.text.contains("Train indoors only"));
        assert!(
            !a.text.chars().any(|ch| ('а'..='я').contains(&ch)),
            "no Cyrillic: {}",
            a.text
        );
    }

    #[test]
    fn rules_in_kazakh() {
        let mut c = ctx(Some(160.0));
        c.lang = Lang::Kk;
        c.city = "Қарағанды".into();
        let a = rules_advice(&c, Profile::Child, None);
        assert!(
            a.text
                .contains("Қарағанды қаласында қазір: AQI 160 — «Зиянды»"),
            "{}",
            a.text
        );
        assert!(a.text.contains("Бүгін үйде"), "{}", a.text);
        assert!(a.text.contains("ең қолайлы уақыт"), "{}", a.text);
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

    async fn fake_llm() -> AiConfig {
        let app = axum::Router::new().fallback(|| async {
            axum::Json(serde_json::json!({"choices": [{"message": {"content": "<think>x</think>• Совет ИИ"}}]}))
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        AiConfig {
            base_url: url,
            api_key: None,
            model: "fake".into(),
        }
    }

    #[tokio::test]
    async fn per_client_limit_protects_the_quota() {
        let advisor = Advisor::new(Some(fake_llm().await), 100)
            .unwrap()
            .with_client_limit(2);
        let c = ctx(Some(120.0));
        for _ in 0..2 {
            let a = advisor
                .advise(&c, Profile::General, Some("?"), None, Some("1.2.3.4"))
                .await;
            assert_eq!(a.source, "ai");
            assert_eq!(a.text, "• Совет ИИ", "think block stripped");
        }
        let limited = advisor
            .advise(&c, Profile::General, Some("?"), None, Some("1.2.3.4"))
            .await;
        assert_eq!(limited.source, "rules");
        assert!(limited.note.unwrap().contains("подряд"));
        // Another visitor is not affected.
        let other = advisor
            .advise(&c, Profile::General, Some("?"), None, Some("5.6.7.8"))
            .await;
        assert_eq!(other.source, "ai");
    }

    #[tokio::test]
    async fn cached_answers_do_not_use_the_limit() {
        let advisor = Advisor::new(Some(fake_llm().await), 100)
            .unwrap()
            .with_client_limit(1);
        let c = ctx(Some(120.0));
        for _ in 0..5 {
            let a = advisor
                .advise(&c, Profile::Child, None, Some("k".into()), Some("1.2.3.4"))
                .await;
            assert_eq!(a.source, "ai");
        }
    }

    #[tokio::test]
    async fn global_limit_still_applies() {
        let advisor = Advisor::new(Some(fake_llm().await), 2)
            .unwrap()
            .with_client_limit(10);
        let c = ctx(Some(120.0));
        for ip in ["a", "b"] {
            assert_eq!(
                advisor
                    .advise(&c, Profile::General, Some("?"), None, Some(ip))
                    .await
                    .source,
                "ai"
            );
        }
        let limited = advisor
            .advise(&c, Profile::General, Some("?"), None, Some("c"))
            .await;
        assert!(
            limited
                .note
                .unwrap()
                .contains("Слишком много запросов к ИИ")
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
                None,
            )
            .await;
        assert_eq!(a.source, "rules");
        assert!(a.note.unwrap().contains("не подключён"));
    }
}
