use axum::http::HeaderMap;
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveDateTime, Timelike, Utc};
use serde::Serialize;

use crate::auth::cookie_value;
use crate::db::{Child, Event};

pub fn tz_offset(headers: &HeaderMap) -> i32 {
    cookie_value(headers, "tz_offset")
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|value| (-840..=840).contains(value))
        .unwrap_or(0)
}

pub fn local_dt(ts: i64, offset: i32) -> DateTime<FixedOffset> {
    let tz = FixedOffset::east_opt(-offset * 60).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    DateTime::<Utc>::from_timestamp(ts, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap())
        .with_timezone(&tz)
}

pub fn local_date(ts: i64, offset: i32) -> NaiveDate {
    local_dt(ts, offset).date_naive()
}

pub fn parse_date(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok()
}

pub fn parse_local_datetime(raw: &str, offset: i32) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let naive = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S"))
        .ok()?;
    Some(naive.and_utc().timestamp() + offset as i64 * 60)
}

pub fn format_local_input(ts: i64, offset: i32) -> String {
    local_dt(ts, offset).format("%Y-%m-%dT%H:%M").to_string()
}

pub fn day_bounds(date: NaiveDate, offset: i32) -> (i64, i64) {
    let start_local = date.and_hms_opt(0, 0, 0).unwrap();
    let end_local = (date + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap();
    let shift = offset as i64 * 60;
    (
        start_local.and_utc().timestamp() + shift,
        end_local.and_utc().timestamp() + shift,
    )
}

pub fn format_time(ts: i64, offset: i32) -> String {
    // 24-hour clock: the Vietnamese convention.
    local_dt(ts, offset).format("%H:%M").to_string()
}

pub fn format_date_long(date: NaiveDate) -> String {
    date.format("%A, %B %-d").to_string()
}

pub fn format_duration_short(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let minutes = seconds / 60;
    if minutes < 1 {
        return "<1p".to_string();
    }
    let hours = minutes / 60;
    let rem_minutes = minutes % 60;
    if hours > 0 && rem_minutes > 0 {
        format!("{hours}g {rem_minutes}p")
    } else if hours > 0 {
        format!("{hours}g")
    } else {
        format!("{rem_minutes}p")
    }
}

/// Formats a whole-minute total as `Xh Ym` / `Xh` / `Ym` (or `0m` for zero).
pub fn format_minutes_short(minutes: i64) -> String {
    let minutes = minutes.max(0);
    let hours = minutes / 60;
    let rem_minutes = minutes % 60;
    if hours > 0 && rem_minutes > 0 {
        format!("{hours}g {rem_minutes}p")
    } else if hours > 0 {
        format!("{hours}g")
    } else {
        format!("{rem_minutes}p")
    }
}

pub fn time_ago(ts: i64, now: i64) -> String {
    let diff = (now - ts).max(0);
    if diff < 45 {
        return "vừa xong".to_string();
    }
    if diff < 3600 {
        return format!("{} phút trước", (diff / 60).max(1));
    }
    if diff < 86400 {
        let hours = diff / 3600;
        let minutes = (diff % 3600) / 60;
        if minutes > 0 {
            format!("{hours}giờ {minutes}phút trước")
        } else {
            format!("{hours}giờ trước")
        }
    } else if diff < 86400 * 7 {
        format!("{} ngày trước", diff / 86400)
    } else {
        format!("{} tuần trước", diff / (86400 * 7))
    }
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

pub fn volume_ml_text(ml: i64, metric: bool) -> String {
    if metric {
        format!("{ml} ml")
    } else {
        let oz = ml as f64 / 29.573_529_562_5;
        let rounded = oz.round();
        if (oz - rounded).abs() < 0.06 {
            format!("{} oz", rounded as i64)
        } else {
            format!("{oz:.1} oz")
        }
    }
}

pub fn weight_text(grams: i64, metric: bool) -> String {
    if metric {
        format!("{:.2} kg", grams as f64 / 1000.0)
    } else {
        format!("{:.1} lb", grams as f64 / 453.592_37)
    }
}

pub fn length_text(mm: i64, metric: bool) -> String {
    if metric {
        format!("{:.1} cm", mm as f64 / 10.0)
    } else {
        format!("{:.1} in", mm as f64 / 25.4)
    }
}

pub fn temperature_text(celsius: f64, metric: bool) -> String {
    if metric {
        format!("{celsius:.1}°C")
    } else {
        format!("{:.1}°F", celsius * 9.0 / 5.0 + 32.0)
    }
}

pub fn input_volume_to_ml(value: f64, metric: bool) -> i64 {
    if metric {
        value.round() as i64
    } else {
        (value * 29.573_529_562_5).round() as i64
    }
}

pub fn input_weight_to_g(value: f64, metric: bool) -> i64 {
    if metric {
        (value * 1000.0).round() as i64
    } else {
        (value * 453.592_37).round() as i64
    }
}

pub fn input_length_to_mm(value: f64, metric: bool) -> i64 {
    if metric {
        (value * 10.0).round() as i64
    } else {
        (value * 25.4).round() as i64
    }
}

pub fn input_temperature_to_c(value: f64, metric: bool) -> f64 {
    if metric {
        value
    } else {
        (value - 32.0) * 5.0 / 9.0
    }
}

fn trim_decimal(value: f64, digits: usize) -> String {
    let mut text = format!("{value:.digits$}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text.is_empty() || text == "-0" {
        "0".to_string()
    } else {
        text
    }
}

/// Stored values formatted back into the unit an edit form shows.
pub fn input_volume_from_ml(ml: i64, metric: bool) -> String {
    if metric {
        ml.to_string()
    } else {
        trim_decimal(ml as f64 / 29.573_529_562_5, 1)
    }
}

pub fn input_weight_from_g(grams: i64, metric: bool) -> String {
    if metric {
        trim_decimal(grams as f64 / 1000.0, 2)
    } else {
        trim_decimal(grams as f64 / 453.592_37, 1)
    }
}

pub fn input_length_from_mm(mm: i64, metric: bool) -> String {
    if metric {
        trim_decimal(mm as f64 / 10.0, 1)
    } else {
        trim_decimal(mm as f64 / 25.4, 1)
    }
}

pub fn input_temperature_from_c(celsius: f64, metric: bool) -> String {
    if metric {
        trim_decimal(celsius, 1)
    } else {
        trim_decimal(celsius * 9.0 / 5.0 + 32.0, 1)
    }
}

// ---------------------------------------------------------------------------
// Which trackers a family has on
// ---------------------------------------------------------------------------

/// Which log kinds a family chose to track, as template-friendly flags.
/// `feeds` covers nursing + bottles, `other` the kinds grouped into the
/// timeline's Other lane, and `any` is whether anything is tracked at all.
#[derive(Clone, Debug, Serialize, Default)]
pub struct TrackingFlags {
    pub sleep: bool,
    pub nursing: bool,
    pub bottle: bool,
    pub diaper: bool,
    pub pumping: bool,
    pub solids: bool,
    pub growth: bool,
    pub medicine: bool,
    pub temperature: bool,
    pub milestone: bool,
    pub feeds: bool,
    pub other: bool,
    pub any: bool,
}

impl TrackingFlags {
    pub fn from_kinds(kinds: &[String]) -> Self {
        let has = |kind: &str| kinds.iter().any(|tracked| tracked == kind);
        let flags = TrackingFlags {
            sleep: has("sleep"),
            nursing: has("nursing"),
            bottle: has("bottle"),
            diaper: has("diaper"),
            pumping: has("pumping"),
            solids: has("solids"),
            growth: has("growth"),
            medicine: has("medicine"),
            temperature: has("temperature"),
            milestone: has("milestone"),
            ..Default::default()
        };
        TrackingFlags {
            feeds: flags.nursing || flags.bottle,
            other: flags.pumping
                || flags.growth
                || flags.medicine
                || flags.temperature
                || flags.milestone,
            any: flags.sleep
                || flags.nursing
                || flags.bottle
                || flags.diaper
                || flags.pumping
                || flags.solids
                || flags.growth
                || flags.medicine
                || flags.temperature
                || flags.milestone,
            ..flags
        }
    }

    pub fn contains(&self, kind: &str) -> bool {
        match kind {
            "sleep" => self.sleep,
            "nursing" => self.nursing,
            "bottle" => self.bottle,
            "diaper" => self.diaper,
            "pumping" => self.pumping,
            "solids" => self.solids,
            "growth" => self.growth,
            "medicine" => self.medicine,
            "temperature" => self.temperature,
            "milestone" => self.milestone,
            // Imported activities predate tracker choices; keep showing them.
            "activity" => true,
            _ => false,
        }
    }
}

/// Drops events whose tracker the family turned off. Events are kept in the
/// database, so they reappear if the tracker is turned back on.
pub fn filter_tracked_events(events: &[Event], tracking: &TrackingFlags) -> Vec<Event> {
    events
        .iter()
        .filter(|event| tracking.contains(&event.kind))
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------
// Age and child views
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub struct ChildView {
    pub id: i64,
    pub name: String,
    pub initial: String,
    pub birth_date: String,
    pub age_label: String,
    pub selected: bool,
    pub sleep_plan: SleepPlanForm,
}

/// Form values and labels for a child's optional sleep goals.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SleepPlanForm {
    pub day_goal_hours: String,
    pub night_goal_hours: String,
    pub wake_window_minutes: String,
    pub default_wake_window: String,
    pub status_label: String,
    pub summary: String,
}

/// Validated sleep goals, stored as canonical minutes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SleepPlan {
    pub day_goal_minutes: Option<i64>,
    pub night_goal_minutes: Option<i64>,
    pub wake_window_override_minutes: Option<i64>,
}

pub fn age_days(birth_date: &str, today: NaiveDate) -> i64 {
    let Ok(birth) = NaiveDate::parse_from_str(birth_date, "%Y-%m-%d") else {
        return 0;
    };
    (today - birth).num_days().max(0)
}

pub fn age_label(birth_date: &str, today: NaiveDate) -> String {
    let days = age_days(birth_date, today);
    if days == 0 {
        return "Sinh hôm nay".to_string();
    }
    if days < 14 {
        return format!("{days} ngày tuổi");
    }
    if days < 60 {
        let weeks = days / 7;
        let rem = days % 7;
        return if rem > 0 {
            format!("{weeks} tuần {rem} ngày")
        } else {
            format!("{weeks} tuần tuổi")
        };
    }
    if days < 730 {
        let months = (days as f64 / 30.4375).floor() as i64;
        let used = (months as f64 * 30.4375).round() as i64;
        let rem_days = (days - used).max(0);
        let weeks = rem_days / 7;
        return if weeks > 0 {
            format!("{months} tháng {weeks} tuần")
        } else {
            format!("{months} tháng tuổi")
        };
    }
    let years = days / 365;
    let rem_days = days % 365;
    let months = rem_days / 30;
    if months > 0 {
        format!("{years} tuổi {months} tháng")
    } else {
        format!("{years} tuổi")
    }
}

pub fn child_views(
    children: &[Child],
    selected_id: Option<i64>,
    offset: i32,
    now: i64,
) -> Vec<ChildView> {
    let today = local_date(now, offset);
    children
        .iter()
        .map(|child| ChildView {
            id: child.id,
            name: child.name.clone(),
            initial: child
                .name
                .chars()
                .find(|ch| ch.is_alphanumeric())
                .map(|ch| ch.to_uppercase().to_string())
                .unwrap_or_else(|| "?".to_string()),
            birth_date: child.birth_date.clone(),
            age_label: age_label(&child.birth_date, today),
            selected: Some(child.id) == selected_id,
            sleep_plan: sleep_plan_form(child, today),
        })
        .collect()
}

pub fn minutes_to_hours_input(minutes: i64) -> String {
    trim_decimal(minutes as f64 / 60.0, 2)
}

/// Builds the settings form values and status label for a child.
pub fn sleep_plan_form(child: &Child, today: NaiveDate) -> SleepPlanForm {
    let default_window = wake_window_minutes(age_days(&child.birth_date, today));
    let mut parts = Vec::new();
    if let Some(minutes) = child.sleep_goal_day_minutes {
        parts.push(format!("mục tiêu ngày {}", format_minutes_short(minutes)));
    }
    if let Some(minutes) = child.sleep_goal_night_minutes {
        parts.push(format!("mục tiêu đêm {}", format_minutes_short(minutes)));
    }
    if let Some(minutes) = child.wake_window_override_minutes {
        parts.push(format!("cửa sổ thức {}", format_minutes_short(minutes)));
    }
    let is_custom = !parts.is_empty();
    let default_label = format_minutes_short(default_window);
    SleepPlanForm {
        day_goal_hours: child
            .sleep_goal_day_minutes
            .map(minutes_to_hours_input)
            .unwrap_or_default(),
        night_goal_hours: child
            .sleep_goal_night_minutes
            .map(minutes_to_hours_input)
            .unwrap_or_default(),
        wake_window_minutes: child
            .wake_window_override_minutes
            .map(|minutes| minutes.to_string())
            .unwrap_or_default(),
        default_wake_window: default_label.clone(),
        status_label: if is_custom {
            "Kế hoạch giấc ngủ riêng".to_string()
        } else {
            "Dùng mặc định theo tuổi".to_string()
        },
        summary: if is_custom {
            format!("Tùy chỉnh: {}.", parts.join(" · "))
        } else {
            format!("Dùng cửa sổ thức mặc định theo tuổi ({default_label}).")
        },
    }
}

fn parse_goal_hours(raw: &str, label: &str) -> Result<Option<i64>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let hours: f64 = raw
        .parse()
        .map_err(|_| format!("{label} phải là số giờ."))?;
    if !hours.is_finite() || hours <= 0.0 || hours > 24.0 {
        return Err(format!("{label} phải lớn hơn 0 và không quá 24 giờ."));
    }
    Ok(Some((hours * 60.0).round() as i64))
}

fn parse_wake_window(raw: &str) -> Result<Option<i64>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let minutes: i64 = raw
        .parse()
        .map_err(|_| "Cửa sổ thức phải là số phút nguyên.".to_string())?;
    if !(15..=720).contains(&minutes) {
        return Err("Cửa sổ thức phải từ 15 đến 720 phút.".to_string());
    }
    Ok(Some(minutes))
}

/// Validates optional sleep goals from form values. Empty fields clear the
/// override and fall back to the age-based default.
pub fn parse_sleep_plan(
    day_hours: &str,
    night_hours: &str,
    wake_minutes: &str,
) -> Result<SleepPlan, String> {
    Ok(SleepPlan {
        day_goal_minutes: parse_goal_hours(day_hours, "Mục tiêu ngủ ngày")?,
        night_goal_minutes: parse_goal_hours(night_hours, "Mục tiêu ngủ đêm")?,
        wake_window_override_minutes: parse_wake_window(wake_minutes)?,
    })
}

// ---------------------------------------------------------------------------
// Sleep guidance and SweetSpot
// ---------------------------------------------------------------------------

pub fn wake_window_minutes(age_days: i64) -> i64 {
    if age_days < 28 {
        45
    } else if age_days < 60 {
        75
    } else if age_days < 90 {
        95
    } else if age_days < 120 {
        120
    } else if age_days < 180 {
        150
    } else if age_days < 270 {
        180
    } else if age_days < 365 {
        215
    } else if age_days < 547 {
        270
    } else {
        330
    }
}

pub fn nap_guidance(age_days: i64) -> &'static str {
    if age_days < 90 {
        "4–5 giấc/ngày"
    } else if age_days < 180 {
        "3–4 giấc/ngày"
    } else if age_days < 270 {
        "2–3 giấc/ngày"
    } else if age_days < 547 {
        "2 giấc/ngày"
    } else if age_days < 1095 {
        "1 giấc/ngày"
    } else {
        "1 giờ nghỉ yên tĩnh/ngày"
    }
}

pub fn typical_sleep_range(age_days: i64) -> &'static str {
    if age_days < 90 {
        "14–17 giờ/ngày"
    } else if age_days < 365 {
        "12–16 giờ/ngày"
    } else if age_days < 547 {
        "11–14 giờ/ngày"
    } else if age_days < 1095 {
        "11–14 giờ/ngày"
    } else {
        "10–13 giờ/ngày"
    }
}

fn expected_sleep_secs(start_ts: i64, age_days: i64, offset: i32) -> i64 {
    let hour = local_dt(start_ts, offset).hour();
    let minutes = if hour >= 19 || hour < 6 {
        11 * 60
    } else if age_days < 60 {
        50
    } else if age_days < 120 {
        60
    } else if age_days < 240 {
        75
    } else if age_days < 365 {
        80
    } else {
        90
    };
    minutes * 60
}

fn observed_wake_window_secs(sleeps: &[Event]) -> Option<(i64, usize)> {
    let mut ordered: Vec<&Event> = sleeps.iter().collect();
    ordered.sort_by_key(|event| event.started_at);
    let mut gaps: Vec<i64> = Vec::new();
    for pair in ordered.windows(2) {
        let Some(prev_end) = pair[0].ended_at else {
            continue;
        };
        // Ignore accidental double-taps and other sub-minute sleep rows.
        if prev_end - pair[0].started_at < 60 {
            continue;
        }
        let next_start = pair[1].started_at;
        if next_start <= prev_end {
            continue;
        }
        let gap = next_start - prev_end;
        if (15 * 60..=6 * 3600).contains(&gap) {
            gaps.push(gap);
        }
    }
    if gaps.is_empty() {
        return None;
    }
    let recent = &gaps[gaps.len().saturating_sub(10)..];
    let total: i64 = recent.iter().sum();
    Some((total / recent.len() as i64, recent.len()))
}

#[derive(Clone, Debug, Serialize)]
pub struct SweetSpotView {
    pub status: String,
    pub headline: String,
    pub subline: String,
    pub detail: String,
    pub ring_label: String,
    pub progress: i64,
    pub typical_window: String,
    pub window_label: String,
    pub nap_guidance: String,
    pub sleep_range: String,
}

#[allow(dead_code)]
pub fn sweetspot(
    age_days: i64,
    recent_sleeps: &[Event],
    active: Option<&Event>,
    now: i64,
    offset: i32,
) -> SweetSpotView {
    sweetspot_with_window(age_days, recent_sleeps, active, now, offset, None)
}

/// Same as [`sweetspot`], but a per-child wake-window override replaces the
/// age-based baseline and recent-log blending when set.
pub fn sweetspot_with_window(
    age_days: i64,
    recent_sleeps: &[Event],
    active: Option<&Event>,
    now: i64,
    offset: i32,
    wake_window_override_minutes: Option<i64>,
) -> SweetSpotView {
    let observed = observed_wake_window_secs(recent_sleeps);
    let custom_window = wake_window_override_minutes.filter(|minutes| *minutes > 0);
    let (baseline, source, window_label, adjusted) = match custom_window {
        Some(minutes) => (
            minutes * 60,
            "thời gian thức tùy chỉnh".to_string(),
            "Thời gian thức tùy chỉnh".to_string(),
            minutes * 60,
        ),
        None => {
            let baseline = wake_window_minutes(age_days) * 60;
            let source = match observed {
                Some((_, count)) => format!(
                    "theo tuổi và {count} khoảng thức gần đây{}",
                    if count == 1 { "" } else { "s" }
                ),
                None => "chỉ theo tuổi".to_string(),
            };
            let adjusted = match observed {
                Some((avg, count)) => {
                    let weight = if count >= 3 { 0.5 } else { 0.25 };
                    let blended =
                        (baseline as f64 * (1.0 - weight) + avg as f64 * weight).round() as i64;
                    blended.clamp(baseline * 65 / 100, baseline * 135 / 100)
                }
                None => baseline,
            };
            (
                baseline,
                source,
                "Thời gian thức điển hình".to_string(),
                adjusted,
            )
        }
    };
    let typical_window = format_duration_short(baseline);

    let mut view = SweetSpotView {
        status: "none".to_string(),
        headline: "Chưa có dự đoán".to_string(),
        subline: "Ghi một giấc ngủ, SweetSpot sẽ ước lượng giấc tiếp theo.".to_string(),
        detail: format!("{window_label} at this age: {typical_window}."),
        ring_label: format_duration_short(baseline),
        progress: 0,
        typical_window: typical_window.clone(),
        window_label,
        nap_guidance: nap_guidance(age_days).to_string(),
        sleep_range: typical_sleep_range(age_days).to_string(),
    };

    if let Some(active) = active {
        let start = active.started_at;
        let elapsed = (now - start).max(0);
        let expected = expected_sleep_secs(start, age_days, offset);
        let wake_at = start + expected;
        let remaining = wake_at - now;
        let progress = if expected > 0 {
            ((elapsed as f64 / expected as f64) * 100.0).clamp(0.0, 100.0) as i64
        } else {
            0
        };
        view.status = "asleep".to_string();
        view.headline = format!("Đã ngủ {}", format_duration_short(elapsed));
        view.subline = if remaining > 0 {
            format!("Thường dậy khoảng {}", format_time(wake_at, offset))
        } else {
            format!("Đã quá giờ dậy dự kiến {}", format_time(wake_at, offset))
        };
        view.detail = format!("Ngủ lúc {} · {source}.", format_time(start, offset));
        view.ring_label = if remaining > 0 {
            format_duration_short(remaining)
        } else {
            "dậy".to_string()
        };
        view.progress = progress;
        return view;
    }

    let last_completed = recent_sleeps
        .iter()
        .filter_map(|event| event.ended_at.map(|end| (event, end)))
        .filter(|(event, end)| *end - event.started_at >= 60)
        .max_by_key(|(_, end)| *end);

    let Some((last, last_wake)) = last_completed else {
        return view;
    };

    let target = last_wake + adjusted;
    let remaining = target - now;
    let progress = if adjusted > 0 {
        (((now - last_wake) as f64 / adjusted as f64) * 100.0).clamp(0.0, 100.0) as i64
    } else {
        100
    };
    let last_sleep_len = last
        .ended_at
        .map(|end| end - last.started_at)
        .unwrap_or(0);
    view.progress = progress;
    view.detail = format!(
        "Giấc trước: {} · Dậy lúc {} · {source}.",
        format_duration_short(last_sleep_len),
        format_time(last_wake, offset)
    );

    if remaining > 0 {
        let minutes = ((remaining + 59) / 60).max(1);
        view.status = "waiting".to_string();
        view.headline = if remaining < 3600 {
            format!("Sau {minutes} phút")
        } else {
            format!("Sau {}", format_duration_short(remaining))
        };
        let target_hour = local_dt(target, offset).hour();
        let label = if target_hour >= 19 || target_hour < 5 {
            "Đến giờ ngủ đêm khoảng"
        } else {
            "Đến giờ ngủ trưa khoảng"
        };
        view.subline = format!("{label} {}", format_time(target, offset));
        view.ring_label = format_duration_short(remaining);
    } else {
        view.status = "open".to_string();
        view.headline = "Đang trong cửa sổ ngủ".to_string();
        view.subline = format!(
            "Mở {}. Để ý dấu hiệu buồn ngủ.",
            time_ago(target, now)
        );
        view.ring_label = "bây giờ".to_string();
    }
    view
}

// ---------------------------------------------------------------------------
// Event display
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct EventText {
    pub title: String,
    pub summary: String,
}

fn diaper_label(subtype: Option<&str>) -> String {
    match subtype.unwrap_or("") {
        "wet" => "Tiểu".to_string(),
        "dirty" => "Ỉa".to_string(),
        "both" => "Tiêu + ỉa".to_string(),
        _ => "Tã".to_string(),
    }
}

fn bottle_label(subtype: Option<&str>) -> Option<&'static str> {
    match subtype.unwrap_or("") {
        "breast_milk" => Some("Sữa mẹ"),
        "formula" => Some("Sữa công thức"),
        "mixed" => Some("Pha trộn"),
        _ => None,
    }
}

fn nursing_parts(event: &Event) -> String {
    let left = event.left_minutes.unwrap_or(0);
    let right = event.right_minutes.unwrap_or(0);
    match (left > 0, right > 0) {
        (true, true) => format!("T {left}p · P {right}p"),
        (true, false) => format!("T {left}p"),
        (false, true) => format!("P {right}p"),
        (false, false) => "Bú mẹ".to_string(),
    }
}

pub fn describe_event(event: &Event, metric: bool, offset: i32) -> EventText {
    match event.kind.as_str() {
        "sleep" => {
            let title = "Ngủ".to_string();
            let summary = match event.ended_at {
                Some(end) => {
                    let duration = format_duration_short(end - event.started_at);
                    format!(
                        "{} – {} · {}",
                        format_time(event.started_at, offset),
                        format_time(end, offset),
                        duration
                    )
                }
                None => format!("Đang ngủ · bắt đầu {}", format_time(event.started_at, offset)),
            };
            EventText { title, summary }
        }
        "nursing" => {
            let total: i64 = event.left_minutes.unwrap_or(0) + event.right_minutes.unwrap_or(0);
            let parts = nursing_parts(event);
            let summary = if total > 0 {
                format!("{parts} · tổng {total} phút")
            } else {
                parts
            };
            EventText {
                title: "Bú mẹ".to_string(),
                summary,
            }
        }
        "bottle" => {
            let mut parts = Vec::new();
            if let Some(subtype) = bottle_label(event.subtype.as_deref()) {
                parts.push(subtype.to_string());
            }
            if let Some(ml) = event.amount_ml {
                parts.push(volume_ml_text(ml, metric));
            }
            if parts.is_empty() {
                parts.push("Bú bình".to_string());
            }
            EventText {
                title: "Bú bình".to_string(),
                summary: parts.join(" · "),
            }
        }
        "diaper" => EventText {
            title: "Tã".to_string(),
            summary: diaper_label(event.subtype.as_deref()),
        },
        "pumping" => {
            let mut parts = Vec::new();
            if let Some(ml) = event.amount_ml {
                parts.push(volume_ml_text(ml, metric));
            }
            if let Some(minutes) = event.duration_minutes {
                if minutes > 0 {
                    parts.push(format!("{minutes} phút"));
                }
            }
            if parts.is_empty() {
                parts.push("Hút sữa".to_string());
            }
            EventText {
                title: "Hút sữa".to_string(),
                summary: parts.join(" · "),
            }
        }
        "solids" => EventText {
            title: "Ăn dặm".to_string(),
            summary: event
                .label
                .clone()
                .filter(|label| !label.trim().is_empty())
                .unwrap_or_else(|| "Bữa ăn".to_string()),
        },
        "growth" => {
            let mut parts = Vec::new();
            if let Some(grams) = event.weight_g {
                parts.push(format!("Cân nặng {}", weight_text(grams, metric)));
            }
            if let Some(mm) = event.height_mm {
                parts.push(format!("Chiều cao {}", length_text(mm, metric)));
            }
            if let Some(mm) = event.head_mm {
                parts.push(format!("Vòng đầu {}", length_text(mm, metric)));
            }
            if parts.is_empty() {
                parts.push("Đo tăng trưởng".to_string());
            }
            EventText {
                title: "Sự phát triển".to_string(),
                summary: parts.join(" · "),
            }
        }
        "medicine" => {
            let mut parts = Vec::new();
            if let Some(label) = event.label.as_deref().filter(|value| !value.trim().is_empty()) {
                parts.push(label.to_string());
            }
            if let Some(dose) = event.dose.as_deref().filter(|value| !value.trim().is_empty()) {
                parts.push(dose.to_string());
            }
            if parts.is_empty() {
                parts.push("Thuốc".to_string());
            }
            EventText {
                title: "Thuốc".to_string(),
                summary: parts.join(" · "),
            }
        }
        "temperature" => EventText {
            title: "Nhiệt độ".to_string(),
            summary: event
                .temperature_c
                .map(|temp| temperature_text(temp, metric))
                .unwrap_or_else(|| "Nhiệt độ".to_string()),
        },
        "milestone" => EventText {
            title: "Bé đạt được".to_string(),
            summary: event
                .label
                .clone()
                .filter(|label| !label.trim().is_empty())
                .unwrap_or_else(|| "Một bước phát triển mới".to_string()),
        },
        "activity" => EventText {
            title: "Chơi".to_string(),
            summary: event
                .label
                .clone()
                .filter(|label| !label.trim().is_empty())
                .unwrap_or_else(|| "Chơi".to_string()),
        },
        _ => EventText {
            title: "Nhật ký".to_string(),
            summary: event.label.clone().unwrap_or_default(),
        },
    }
}

pub fn when_label(event: &Event, offset: i32, now: i64) -> String {
    let event_date = local_date(event.started_at, offset);
    let today = local_date(now, offset);
    let time = format_time(event.started_at, offset);
    if event_date == today {
        format!("{time} · {}", time_ago(event.started_at, now))
    } else if Some(event_date) == today.pred_opt() {
        format!("Hôm qua {time}")
    } else {
        format!("{}, {time}", event_date.format("%b %-d"))
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EventView {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub when_label: String,
    pub note: String,
    pub caregiver: String,
}

fn csv_field(value: &str) -> String {
    if value.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn utc_rfc3339(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

/// Export a child's log history as CSV, oldest first, with local date/time
/// and human-readable summaries alongside the UTC timestamps.
pub fn events_csv(events: &[Event], offset: i32, metric: bool) -> String {
    let mut out = String::from(
        "Ngày,Giờ,Loại,Tiêu đề,Tóm tắt,Ghi chú,Người chăm,Bắt đầu (UTC),Kết thúc (UTC)\n",
    );
    for event in events {
        let text = describe_event(event, metric, offset);
        let fields = [
            local_date(event.started_at, offset)
                .format("%Y-%m-%d")
                .to_string(),
            format_time(event.started_at, offset),
            event.kind.clone(),
            text.title,
            text.summary,
            event.note.clone().unwrap_or_default(),
            event.created_by_name.clone(),
            utc_rfc3339(event.started_at),
            event.ended_at.map(utc_rfc3339).unwrap_or_default(),
        ];
        let line = fields
            .iter()
            .map(|field| csv_field(field))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

pub fn event_view(event: &Event, offset: i32, now: i64, metric: bool) -> EventView {
    let text = describe_event(event, metric, offset);
    EventView {
        id: event.id,
        kind: event.kind.clone(),
        title: text.title,
        summary: text.summary,
        when_label: when_label(event, offset, now),
        note: event.note.clone().unwrap_or_default(),
        caregiver: event.created_by_name.clone(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct TileView {
    pub kind: String,
    pub title: String,
    pub summary: String,
}

pub fn tile_summary(kind: &str, latest: Option<&Event>, now: i64, metric: bool) -> String {
    let Some(event) = latest else {
        return "Chạm để ghi".to_string();
    };
    let ago = time_ago(event.started_at, now);
    match kind {
        "nursing" => {
            let left = event.left_minutes.unwrap_or(0);
            let right = event.right_minutes.unwrap_or(0);
            let parts = if left > 0 && right > 0 {
                format!("T {left}p · P {right}p")
            } else if left > 0 {
                format!("T {left}p")
            } else if right > 0 {
                format!("P {right}p")
            } else {
                "Bú mẹ".to_string()
            };
            format!("{parts} · {ago}")
        }
        "bottle" => {
            let volume = event
                .amount_ml
                .map(|ml| volume_ml_text(ml, metric))
                .unwrap_or_else(|| "Bú bình".to_string());
            format!("{volume} · {ago}")
        }
        "diaper" => format!("{} · {ago}", diaper_label(event.subtype.as_deref())),
        "pumping" => {
            let value = if let Some(ml) = event.amount_ml {
                volume_ml_text(ml, metric)
            } else if let Some(minutes) = event.duration_minutes {
                format!("{minutes} phút")
            } else {
                "Hút sữa".to_string()
            };
            format!("{value} · {ago}")
        }
        "solids" => {
            let foods = event
                .label
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("Bữa ăn");
            format!("{foods} · {ago}")
        }
        "growth" => {
            let measure = if let Some(grams) = event.weight_g {
                weight_text(grams, metric)
            } else if let Some(mm) = event.height_mm {
                length_text(mm, metric)
            } else if let Some(mm) = event.head_mm {
                length_text(mm, metric)
            } else {
                "Đo tăng trưởng".to_string()
            };
            format!("{measure} · {ago}")
        }
        "medicine" => {
            let name = event
                .label
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("Thuốc");
            format!("{name} · {ago}")
        }
        "temperature" => {
            let temp = event
                .temperature_c
                .map(|value| temperature_text(value, metric))
                .unwrap_or_else(|| "Nhiệt độ".to_string());
            format!("{temp} · {ago}")
        }
        "milestone" => {
            let label = event
                .label
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("Bé đạt được");
            format!("{label} · {ago}")
        }
        _ => ago,
    }
}

// ---------------------------------------------------------------------------
// Growth summary
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub struct GrowthMetric {
    pub label: String,
    pub value: String,
    pub change: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct GrowthChartPoint {
    pub cx: f64,
    pub cy: f64,
    pub value: String,
    pub date_label: String,
    pub tooltip: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct GrowthChart {
    pub kind: String,
    pub label: String,
    pub count: usize,
    pub latest: String,
    pub first_date: String,
    pub last_date: String,
    pub points: Vec<GrowthChartPoint>,
    pub polyline: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct GrowthSummary {
    pub metrics: Vec<GrowthMetric>,
    pub charts: Vec<GrowthChart>,
}

fn signed_weight_delta(grams: i64, metric: bool) -> Option<String> {
    let (value, unit) = if metric {
        (grams as f64 / 1000.0, "kg")
    } else {
        (grams as f64 / 453.592_37, "lb")
    };
    let scale = if metric { 100.0 } else { 10.0 };
    let rounded = (value * scale).round() / scale;
    if rounded == 0.0 {
        return None;
    }
    Some(if metric {
        format!("{rounded:+.2} {unit}")
    } else {
        format!("{rounded:+.1} {unit}")
    })
}

fn signed_length_delta(mm: i64, metric: bool) -> Option<String> {
    let (value, unit) = if metric {
        (mm as f64 / 10.0, "cm")
    } else {
        (mm as f64 / 25.4, "in")
    };
    let rounded = (value * 10.0).round() / 10.0;
    if rounded == 0.0 {
        return None;
    }
    Some(format!("{rounded:+.1} {unit}"))
}

fn growth_metric<F, D>(
    label: &str,
    events: &[Event],
    field: F,
    value_text: fn(i64, bool) -> String,
    delta_text: D,
    metric: bool,
    offset: i32,
) -> Option<GrowthMetric>
where
    F: Fn(&Event) -> Option<i64>,
    D: Fn(i64, bool) -> Option<String>,
{
    let (index, value) = events
        .iter()
        .enumerate()
        .find_map(|(index, event)| field(event).map(|value| (index, value)))?;
    let change = match events[index + 1..]
        .iter()
        .find_map(|event| field(event).map(|previous| (previous, event.started_at)))
    {
        Some((previous, previous_at)) => {
            let when = local_dt(previous_at, offset).format("%b %-d").to_string();
            if value == previous {
                format!("Không đổi từ {when}")
            } else {
                match delta_text(value - previous, metric) {
                    Some(text) => format!("{text} từ {when}"),
                    None => format!("Không đổi từ {when}"),
                }
            }
        }
        None => "Lần đo đầu".to_string(),
    };
    Some(GrowthMetric {
        label: label.to_string(),
        value: value_text(value, metric),
        change,
    })
}

/// Latest weight, height and head measurement with the change since the
/// previous record of that measurement. Events are newest first.
pub fn growth_summary(events: &[Event], metric: bool, offset: i32) -> GrowthSummary {
    let mut metrics = Vec::new();
    if let Some(weight) = growth_metric(
        "Cân nặng",
        events,
        |event| event.weight_g,
        weight_text,
        signed_weight_delta,
        metric,
        offset,
    ) {
        metrics.push(weight);
    }
    if let Some(height) = growth_metric(
        "Chiều cao",
        events,
        |event| event.height_mm,
        length_text,
        signed_length_delta,
        metric,
        offset,
    ) {
        metrics.push(height);
    }
    if let Some(head) = growth_metric(
        "Vòng đầu",
        events,
        |event| event.head_mm,
        length_text,
        signed_length_delta,
        metric,
        offset,
    ) {
        metrics.push(head);
    }
    let mut charts = Vec::new();
    if let Some(chart) = growth_chart(
        "weight",
        "Cân nặng",
        events,
        |event| event.weight_g,
        weight_text,
        metric,
        offset,
    ) {
        charts.push(chart);
    }
    if let Some(chart) = growth_chart(
        "height",
        "Chiều cao",
        events,
        |event| event.height_mm,
        length_text,
        metric,
        offset,
    ) {
        charts.push(chart);
    }
    if let Some(chart) = growth_chart(
        "head",
        "Vòng đầu",
        events,
        |event| event.head_mm,
        length_text,
        metric,
        offset,
    ) {
        charts.push(chart);
    }
    GrowthSummary { metrics, charts }
}

const GROWTH_CHART_WIDTH: f64 = 320.0;
const GROWTH_CHART_HEIGHT: f64 = 130.0;
const GROWTH_CHART_PAD_X: f64 = 12.0;
const GROWTH_CHART_PAD_Y: f64 = 14.0;

/// Builds a time-scaled SVG chart for one measurement type. A single
/// measurement becomes one centered point; several measurements are placed
/// by date so irregular gaps stay visible.
fn growth_chart(
    kind: &str,
    label: &str,
    events: &[Event],
    field: fn(&Event) -> Option<i64>,
    value_text: fn(i64, bool) -> String,
    metric: bool,
    offset: i32,
) -> Option<GrowthChart> {
    let mut series: Vec<(i64, i64)> = events
        .iter()
        .filter_map(|event| field(event).map(|value| (event.started_at, value)))
        .collect();
    if series.is_empty() {
        return None;
    }
    series.sort_by_key(|(started_at, _)| *started_at);
    let min_time = series.first().map(|(started_at, _)| *started_at).unwrap_or(0);
    let max_time = series.last().map(|(started_at, _)| *started_at).unwrap_or(0);
    let min_value = series.iter().map(|(_, value)| *value).min().unwrap_or(0);
    let max_value = series.iter().map(|(_, value)| *value).max().unwrap_or(0);
    let time_range = (max_time - min_time) as f64;
    let value_range = (max_value - min_value) as f64;
    let plot_width = GROWTH_CHART_WIDTH - 2.0 * GROWTH_CHART_PAD_X;
    let plot_height = GROWTH_CHART_HEIGHT - 2.0 * GROWTH_CHART_PAD_Y;
    let mut points = Vec::with_capacity(series.len());
    for (started_at, value) in &series {
        let cx = if time_range > 0.0 {
            GROWTH_CHART_PAD_X + ((*started_at - min_time) as f64 / time_range) * plot_width
        } else {
            GROWTH_CHART_WIDTH / 2.0
        };
        let cy = if value_range > 0.0 {
            GROWTH_CHART_PAD_Y
                + (1.0 - ((*value - min_value) as f64 / value_range)) * plot_height
        } else {
            GROWTH_CHART_PAD_Y + plot_height / 2.0
        };
        let cx = (cx * 10.0).round() / 10.0;
        let cy = (cy * 10.0).round() / 10.0;
        let value_label = value_text(*value, metric);
        let date_label = local_dt(*started_at, offset)
            .format("%b %-d, %Y")
            .to_string();
        let tooltip = format!("{date_label} · {value_label}");
        points.push(GrowthChartPoint {
            cx,
            cy,
            value: value_label,
            date_label,
            tooltip,
        });
    }
    let polyline = if points.len() >= 2 {
        points
            .iter()
            .map(|point| format!("{},{}", point.cx, point.cy))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        String::new()
    };
    let latest = points
        .last()
        .map(|point| point.value.clone())
        .unwrap_or_default();
    Some(GrowthChart {
        kind: kind.to_string(),
        label: label.to_string(),
        count: points.len(),
        latest,
        first_date: local_dt(min_time, offset).format("%b %-d").to_string(),
        last_date: local_dt(max_time, offset).format("%b %-d").to_string(),
        points,
        polyline,
    })
}

// ---------------------------------------------------------------------------
// Today / reports / timeline / week chart
// ---------------------------------------------------------------------------

fn overlap_secs(start: i64, end: i64, range_start: i64, range_end: i64) -> i64 {
    let left = start.max(range_start);
    let right = end.min(range_end);
    (right - left).max(0)
}

pub fn sleep_secs_in_range(
    events: &[Event],
    range_start: i64,
    range_end: i64,
    now: i64,
) -> i64 {
    events
        .iter()
        .filter(|event| event.kind == "sleep")
        .map(|event| {
            let end = event.ended_at.unwrap_or(now).min(range_end);
            overlap_secs(event.started_at, end, range_start, range_end)
        })
        .sum()
}

pub fn longest_sleep_secs_in_range(
    events: &[Event],
    range_start: i64,
    range_end: i64,
    now: i64,
) -> i64 {
    events
        .iter()
        .filter(|event| event.kind == "sleep")
        .map(|event| {
            let end = event.ended_at.unwrap_or(now).min(range_end);
            overlap_secs(event.started_at, end, range_start, range_end)
        })
        .max()
        .unwrap_or(0)
}

/// Splits sleep in a local day into day (06:00–19:00) and night (the rest).
pub fn day_night_sleep_secs(events: &[Event], day_start: i64, now: i64) -> (i64, i64) {
    let day_begin = day_start + 6 * 3600;
    let night_begin = day_start + 19 * 3600;
    let day_end = day_start + 86400;
    let day_secs = sleep_secs_in_range(events, day_begin, night_begin, now);
    let night_secs = sleep_secs_in_range(events, day_start, day_begin, now)
        + sleep_secs_in_range(events, night_begin, day_end, now);
    (day_secs, night_secs)
}

/// Describes today's day/night sleep against the child's optional goals.
/// Returns `None` when the child has no goals set.
pub fn sleep_goal_line(child: &Child, day_secs: i64, night_secs: i64) -> Option<String> {
    let duration = |secs: i64| {
        if secs <= 0 {
            "0p".to_string()
        } else {
            format_duration_short(secs)
        }
    };
    let mut parts = Vec::new();
    if let Some(goal) = child.sleep_goal_day_minutes {
        parts.push(format!(
            "Ngủ ngày {} / mục tiêu {}",
            duration(day_secs),
            format_minutes_short(goal)
        ));
    }
    if let Some(goal) = child.sleep_goal_night_minutes {
        parts.push(format!(
            "Ngủ đêm {} / mục tiêu {}",
            duration(night_secs),
            format_minutes_short(goal)
        ));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn event_overlaps_day(event: &Event, day_start: i64, day_end: i64, now: i64) -> bool {
    if event.kind == "sleep" {
        let end = event.ended_at.unwrap_or(now);
        event.started_at < day_end && end > day_start
    } else {
        // Point-in-time logs (including nursing) belong to the day they
        // started. Treating nursing as a range like sleep would duplicate a
        // midnight-crossing session into the next day while summary totals
        // only count it on its start day.
        event.started_at >= day_start && event.started_at < day_end
    }
}

pub fn events_for_day(
    events: &[Event],
    day_start: i64,
    day_end: i64,
    now: i64,
) -> Vec<Event> {
    events
        .iter()
        .filter(|event| event_overlaps_day(event, day_start, day_end, now))
        .cloned()
        .collect()
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct TodaySummary {
    pub sleep: String,
    pub sleep_hint: String,
    pub feeds: String,
    pub feeds_hint: String,
    pub diapers: String,
    pub diapers_hint: String,
    pub pumping: String,
    pub pumping_hint: String,
    pub solids: String,
    pub solids_hint: String,
    pub medicines: String,
    pub medicines_hint: String,
    pub temperature: String,
    pub temperature_hint: String,
}

pub fn today_summary_text(
    child_name: &str,
    date_label: &str,
    summary: &TodaySummary,
    tracking: &TrackingFlags,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!("👶 {child_name} — Hôm nay ({date_label})"));
    if tracking.sleep {
        lines.push(format!("😴 Ngủ: {} ({})", summary.sleep, summary.sleep_hint));
    }
    if tracking.feeds {
        lines.push(format!("🍼 Bú: {} ({})", summary.feeds, summary.feeds_hint));
    }
    if tracking.diaper {
        lines.push(format!("🧷 Tã: {} ({})", summary.diapers, summary.diapers_hint));
    }
    if tracking.pumping {
        lines.push(format!("🥛 Hút sữa: {} ({})", summary.pumping, summary.pumping_hint));
    }
    if tracking.solids {
        lines.push(format!("🥣 Ăn dặm: {} ({})", summary.solids, summary.solids_hint));
    }
    if tracking.medicine {
        lines.push(format!(
            "💊 Thuốc: {} ({})",
            summary.medicines, summary.medicines_hint
        ));
    }
    if tracking.temperature {
        lines.push(format!(
            "🌡️ Nhiệt độ: {} ({})",
            summary.temperature, summary.temperature_hint
        ));
    }
    if lines.len() == 1 {
        lines.push("Chưa bật theo dõi nào.".to_string());
    }
    lines.join("\n")
}


pub fn today_summary(
    events: &[Event],
    day_start: i64,
    day_end: i64,
    now: i64,
    metric: bool,
) -> TodaySummary {
    let sleep_secs = sleep_secs_in_range(events, day_start, day_end, now);
    let sleep_count = events
        .iter()
        .filter(|event| {
            if event.kind != "sleep" {
                return false;
            }
            let end = event.ended_at.unwrap_or(now).min(day_end);
            let start = event.started_at.max(day_start);
            end > start
        })
        .count();
    let sleep_hint = if sleep_count == 0 {
        "chưa có giấc nào".to_string()
    } else {
        let mut parts = vec![match sleep_count {
            1 => "1 giấc".to_string(),
            n => format!("{n} giấc"),
        }];
        let longest = longest_sleep_secs_in_range(events, day_start, day_end, now);
        if longest > 0 {
            parts.push(format!("dài nhất {}", format_duration_short(longest)));
        }
        let last_wake = events
            .iter()
            .filter(|event| event.kind == "sleep")
            .filter_map(|event| {
                let end = event.ended_at.unwrap_or(now).min(day_end);
                let start = event.started_at.max(day_start);
                if end > start {
                    Some(event.ended_at.unwrap_or(now))
                } else {
                    None
                }
            })
            .max();
        if let Some(last) = last_wake {
            parts.push(format!("gần nhất {}", time_ago(last, now)));
        }
        parts.join(" · ")
    };
    let feed_events: Vec<&Event> = events
        .iter()
        .filter(|event| {
            matches!(event.kind.as_str(), "nursing" | "bottle")
                && event.started_at >= day_start
                && event.started_at < day_end
        })
        .collect();
    let nursing_count = feed_events
        .iter()
        .filter(|event| event.kind == "nursing")
        .count();
    let bottle_count = feed_events
        .iter()
        .filter(|event| event.kind == "bottle")
        .count();
    let bottle_ml: i64 = feed_events
        .iter()
        .filter(|event| event.kind == "bottle")
        .filter_map(|event| event.amount_ml)
        .sum();
    let feeds_hint = if feed_events.is_empty() {
        "chưa bú gì".to_string()
    } else {
        let mut parts = Vec::new();
        if nursing_count > 0 {
            parts.push(format!("{nursing_count} lần bú mẹ"));
        }
        if bottle_count > 0 {
            parts.push(format!("{bottle_count} bình"));
        }
        if bottle_ml > 0 {
            parts.push(volume_ml_text(bottle_ml, metric));
        }
        if let Some(last) = feed_events.iter().map(|event| event.started_at).max() {
            parts.push(format!("gần nhất {}", time_ago(last, now)));
        }
        parts.join(" · ")
    };

    let diaper_events: Vec<&Event> = events
        .iter()
        .filter(|event| {
            event.kind == "diaper"
                && event.started_at >= day_start
                && event.started_at < day_end
        })
        .collect();
    let wet = diaper_events
        .iter()
        .filter(|event| matches!(event.subtype.as_deref(), Some("wet") | Some("both")))
        .count();
    let dirty = diaper_events
        .iter()
        .filter(|event| matches!(event.subtype.as_deref(), Some("dirty") | Some("both")))
        .count();
    let diapers_hint = if diaper_events.is_empty() {
        "chưa thay tã".to_string()
    } else {
        let last = diaper_events
            .iter()
            .map(|event| event.started_at)
            .max()
            .unwrap_or(0);
        format!("{wet} tiễu · {dirty} ỉa · gần nhất {}", time_ago(last, now))
    };

    let pump_events: Vec<&Event> = events
        .iter()
        .filter(|event| {
            event.kind == "pumping"
                && event.started_at >= day_start
                && event.started_at < day_end
        })
        .collect();
    let pump_ml: i64 = pump_events.iter().filter_map(|event| event.amount_ml).sum();
    let pumping_hint = if pump_events.is_empty() {
        "chưa có buổi nào".to_string()
    } else {
        let last = pump_events
            .iter()
            .map(|event| event.started_at)
            .max()
            .unwrap_or(0);
        format!(
            "{} buổi · gần nhất {}",
            pump_events.len(),
            time_ago(last, now)
        )
    };

    let solid_events: Vec<&Event> = events
        .iter()
        .filter(|event| {
            event.kind == "solids"
                && event.started_at >= day_start
                && event.started_at < day_end
        })
        .collect();
    let solids_hint = if solid_events.is_empty() {
        "chưa có bữa nào".to_string()
    } else {
        let last = solid_events
            .iter()
            .map(|event| event.started_at)
            .max()
            .unwrap_or(0);
        format!(
            "{} bữa · gần nhất {}",
            solid_events.len(),
            time_ago(last, now)
        )
    };

    let medicine_events: Vec<&Event> = events
        .iter()
        .filter(|event| {
            event.kind == "medicine"
                && event.started_at >= day_start
                && event.started_at < day_end
        })
        .collect();
    let medicines_hint = if medicine_events.is_empty() {
        "chưa uống gì".to_string()
    } else {
        let last = medicine_events
            .iter()
            .map(|event| event.started_at)
            .max()
            .unwrap_or(0);
        format!(
            "{} liều · gần nhất {}",
            medicine_events.len(),
            time_ago(last, now)
        )
    };

    let temp_events: Vec<&Event> = events
        .iter()
        .filter(|event| {
            event.kind == "temperature"
                && event.started_at >= day_start
                && event.started_at < day_end
        })
        .collect();
    let (temperature, temperature_hint) = if temp_events.is_empty() {
        ("--".to_string(), "chưa đo".to_string())
    } else {
        let latest = temp_events
            .iter()
            .max_by_key(|event| event.started_at)
            .unwrap();
        let value = latest
            .temperature_c
            .map(|temp| temperature_text(temp, metric))
            .unwrap_or_else(|| "--".to_string());
        let hint = if temp_events.len() == 1 {
            format!("1 lần đo · gần nhất {}", time_ago(latest.started_at, now))
        } else {
            format!(
                "{} lần đo · gần nhất {}",
                temp_events.len(),
                time_ago(latest.started_at, now)
            )
        };
        (value, hint)
    };

    TodaySummary {
        sleep: if sleep_secs > 0 {
            format_duration_short(sleep_secs)
        } else {
            "0p".to_string()
        },
        sleep_hint,
        feeds: feed_events.len().to_string(),
        feeds_hint,
        diapers: diaper_events.len().to_string(),
        diapers_hint,
        pumping: if pump_events.is_empty() {
            "0".to_string()
        } else if pump_ml > 0 {
            volume_ml_text(pump_ml, metric)
        } else {
            format_duration_short(
                pump_events
                    .iter()
                    .filter_map(|event| event.duration_minutes)
                    .sum::<i64>()
                    * 60,
            )
        },
        pumping_hint,
        solids: solid_events.len().to_string(),
        solids_hint,
        medicines: medicine_events.len().to_string(),
        medicines_hint,
        temperature,
        temperature_hint,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct TimelineBlock {
    pub left: String,
    pub width: String,
    pub kind: String,
    pub tooltip: String,
    pub is_dot: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TimelineLane {
    pub name: String,
    pub blocks: Vec<TimelineBlock>,
}

fn pct_in_day(ts: i64, day_start: i64, day_end: i64) -> f64 {
    let span = (day_end - day_start).max(1) as f64;
    ((ts - day_start) as f64 / span * 100.0).clamp(0.0, 100.0)
}

fn make_block(
    event: &Event,
    day_start: i64,
    day_end: i64,
    now: i64,
    metric: bool,
    offset: i32,
    is_dot: bool,
) -> TimelineBlock {
    let (start, end) = if event.kind == "sleep" {
        (event.started_at, event.ended_at.unwrap_or(now))
    } else if event.kind == "nursing" {
        (event.started_at, event.ended_at.unwrap_or(event.started_at))
    } else {
        (event.started_at, event.started_at)
    };
    let clipped_start = start.max(day_start);
    let clipped_end = end.min(day_end).max(clipped_start);
    let left_pct = pct_in_day(clipped_start, day_start, day_end);
    let mut width_pct = (clipped_end - clipped_start) as f64 / (day_end - day_start).max(1) as f64 * 100.0;
    if width_pct < 0.6 {
        width_pct = 0.6;
    }
    width_pct = width_pct.min((100.0 - left_pct).max(0.6));
    let text = describe_event(event, metric, offset);
    let tooltip = format!("{} · {} · {}", text.title, text.summary, time_ago(event.started_at, now));
    TimelineBlock {
        left: format!("{left_pct:.2}"),
        width: format!("{width_pct:.2}"),
        kind: event.kind.clone(),
        tooltip,
        is_dot,
    }
}

pub fn build_timeline(
    day_events: &[Event],
    day_start: i64,
    day_end: i64,
    now: i64,
    metric: bool,
    offset: i32,
    tracking: &TrackingFlags,
) -> Vec<TimelineLane> {
    let mut sleep = Vec::new();
    let mut feeds = Vec::new();
    let mut diapers = Vec::new();
    let mut other = Vec::new();

    for event in day_events {
        match event.kind.as_str() {
            "sleep" => sleep.push(make_block(event, day_start, day_end, now, metric, offset, false)),
            "nursing" => feeds.push(make_block(event, day_start, day_end, now, metric, offset, false)),
            "bottle" | "solids" => {
                feeds.push(make_block(event, day_start, day_end, now, metric, offset, true))
            }
            "diaper" => diapers.push(make_block(event, day_start, day_end, now, metric, offset, true)),
            _ => other.push(make_block(event, day_start, day_end, now, metric, offset, true)),
        }
    }

    let mut lanes = Vec::new();
    if tracking.sleep {
        lanes.push(TimelineLane {
            name: "Ngủ".to_string(),
            blocks: sleep,
        });
    }
    if tracking.feeds || tracking.solids {
        lanes.push(TimelineLane {
            name: "Bú".to_string(),
            blocks: feeds,
        });
    }
    if tracking.diaper {
        lanes.push(TimelineLane {
            name: "Tã".to_string(),
            blocks: diapers,
        });
    }
    // Imported activities always show (see TrackingFlags::contains), so keep
    // the Other lane whenever it holds anything.
    if tracking.other || !other.is_empty() {
        lanes.push(TimelineLane {
            name: "Khác".to_string(),
            blocks: other,
        });
    }
    lanes
}

#[derive(Clone, Debug, Serialize)]
pub struct DayBar {
    pub date: String,
    pub label: String,
    pub date_label: String,
    pub hours_label: String,
    pub pct: i64,
    pub is_today: bool,
    pub is_selected: bool,
}

pub fn build_week_bars(
    sleep_events: &[Event],
    end_date: NaiveDate,
    days: i64,
    offset: i32,
    now: i64,
    selected: Option<NaiveDate>,
) -> Vec<DayBar> {
    let today = local_date(now, offset);
    let start_date = end_date - Duration::days(days - 1);
    let mut hours_per_day = Vec::new();
    let mut max_hours: f64 = 14.0;
    for index in 0..days {
        let date = start_date + Duration::days(index);
        let (start, end) = day_bounds(date, offset);
        let secs = sleep_secs_in_range(sleep_events, start, end, now);
        let hours = secs as f64 / 3600.0;
        max_hours = max_hours.max(hours);
        hours_per_day.push((date, hours));
    }
    hours_per_day
        .into_iter()
        .map(|(date, hours)| DayBar {
            date: date.format("%Y-%m-%d").to_string(),
            label: date.format("%a").to_string(),
            date_label: format_date_long(date),
            hours_label: format!("{hours:.1}"),
            pct: ((hours / max_hours) * 100.0).round().clamp(0.0, 100.0) as i64,
            is_today: date == today,
            is_selected: Some(date) == selected,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Insights
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub struct InsightCard {
    pub label: String,
    pub value: String,
    pub hint: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Guidance {
    pub title: String,
    pub sleep: String,
    pub feeding: String,
    pub play: String,
    /// The EASY cycle for this age (see [`easy_guidance`]).
    pub easy: String,
}

pub fn guidance_for_age(age_days: i64) -> Guidance {
    let (title, sleep, feeding, play) = if age_days < 90 {
        (
            "Sơ sinh · 0–3 tháng",
            "Sơ sinh ngủ 14–17 giờ/ngày, thành nhiều giấc ngắn. Thời gian thức ban đầu thường 45–90 phút. Để ý dấu hiệu buồn ngủ như ngáp hoặc nhìn xa.",
            "Khoảng 8–12 cữ/ngày. Cho bú khi bé có dấu hiệu đói: tìm vú, mút tay, quay về phía chạm vào má.",
            "Giữ thời gian thức ngắn và yên tĩnh. Nói chuyện, hát, da kề da, và cho nằm súp ngắn có người trông.",
        )
    } else if age_days < 180 {
        (
            "3–6 tháng",
            "Đa số bé ngủ 12–16 giờ/ngày, 3–4 giấc. Thời gian thức thường 1,5–2,5 giờ.",
            "Sữa vẫn là thức ăn chính. Khoảng 6 tháng, hỏi bác sĩ nhi khi nào bắt đầu ăn dặm — nhất là thực phẩm giàu sắt — và về dị ứng.",
            "Bé tập với, vỗ tay và lật. Đọc to và kể cho con nghe những gì mẹ đang làm trong ngày.",
        )
    } else if age_days < 270 {
        (
            "6–9 tháng",
            "Hướng tới 12–15 giờ/ngày. Đa số bé ngủ 2–3 giấc và bắt đầu ngủ đêm dài hơn.",
            "Cho ăn thực phẩm giàu sắt cùng sữa mẹ hoặc sữa công thức. Giới thiệu kết cấu mới từ từ và ở bên cạnh bé trong bữa ăn.",
            "Tập ngồi và với, chơi ú à. Dọn sàn thoáng để bé lật, trườn và tập bò.",
        )
    } else if age_days < 365 {
        (
            "9–12 tháng",
            "Nhiều bé ngủ 12–15 giờ/ngày với 2 giấc. Thói quen trước giờ ngủ đều đặn thường giúp ích.",
            "Cho 3 bữa chính và phụ, đa dạng kết cấu. Để bé tự cầm thức ăn mềm và tự ăn.",
            "Bé tập đứng dậy, vịn đi và bập bẹ. Gọi tên mọi vật và đáp lại âm thanh của con.",
        )
    } else if age_days < 548 {
        (
            "12–18 tháng",
            "Trẻ tập đi cần 11–14 giờ/ngày. Nhiều bé bỏ giấc thứ hai ở giai đoạn này.",
            "Cho 3 bữa chính và 2 bữa phụ. Cho sữa bằng cốc mở và hạn chế nước ép.",
            "Đi, chỉ tay và những từ đầu tiên phát triển nhanh. Đưa lựa chọn đơn giản — \"cái này hay cái kia?\" — và gọi tên cảm xúc.",
        )
    } else if age_days < 1096 {
        (
            "18–36 tháng",
            "Trẻ ngủ 11–14 giờ/ngày. Nhiều bé vẫn ngủ trưa 1 giấc; nếu bỏ giấc thì giờ nghỉ yên tĩnh cũng được.",
            "Cho ăn đúng bữa. Bày thức ăn và để con tự quyết định ăn bao nhiêu.",
            "Nhiều vận động, chơi giả vờ và cảm xúc mạnh. Phản ứng bình tĩnh, nhất quán sẽ giúp con.",
        )
    } else {
        (
            "3+ tuổi",
            "Trẻ mẫu giáo cần 10–13 giờ/ngày. Đa số không ngủ trưa nữa, nhưng 1 giờ nghỉ yên tĩnh vẫn có ích.",
            "Giữ bữa ăn đều đặn, nước lọc là đồ uống thường ngày. Để con giúp chọn đồ ăn và làm việc nhỏ.",
            "Chơi vận động mỗi ngày. Thử trò chơi luân phiên và đọc sách cùng con.",
        )
    };
    Guidance {
        title: title.to_string(),
        sleep: sleep.to_string(),
        feeding: feeding.to_string(),
        play: play.to_string(),
        easy: easy_guidance(age_days),
    }
}

pub fn build_insight_cards(
    events: &[Event],
    end_date: NaiveDate,
    offset: i32,
    now: i64,
    metric: bool,
    tracking: &TrackingFlags,
) -> Vec<InsightCard> {
    let days = 7i64;
    let start_date = end_date - Duration::days(days - 1);
    let (_, week_end) = day_bounds(end_date, offset);
    let (week_start, _) = day_bounds(start_date, offset);

    let total_sleep: i64 = (0..days)
        .map(|index| {
            let date = start_date + Duration::days(index);
            let (start, end) = day_bounds(date, offset);
            sleep_secs_in_range(events, start, end, now)
        })
        .sum();
    let avg_sleep_hours = total_sleep as f64 / 3600.0 / days as f64;

    let mut nap_total = 0i64;
    for index in 0..days {
        let date = start_date + Duration::days(index);
        let (start, end) = day_bounds(date, offset);
        nap_total += events
            .iter()
            .filter(|event| {
                event.kind == "sleep"
                    && event.started_at >= start
                    && event.started_at < end
                    && local_dt(event.started_at, offset).hour() >= 6
                    && local_dt(event.started_at, offset).hour() < 20
            })
            .count() as i64;
    }
    let avg_naps = nap_total as f64 / days as f64;

    let week_sleeps: Vec<Event> = events
        .iter()
        .filter(|event| {
            if event.kind != "sleep" || event.started_at >= week_end {
                return false;
            }
            let end = event.ended_at.unwrap_or(now);
            end > week_start
        })
        .cloned()
        .collect();
    let avg_wake = observed_wake_window_secs(&week_sleeps)
        .map(|(secs, _)| format_duration_short(secs))
        .unwrap_or_else(|| "—".to_string());

    let week_bottles: Vec<&Event> = events
        .iter()
        .filter(|event| {
            event.kind == "bottle"
                && event.started_at >= week_start
                && event.started_at < week_end
                && event.amount_ml.is_some()
        })
        .collect();
    let avg_bottle = if week_bottles.is_empty() {
        "—".to_string()
    } else {
        let total_ml: i64 = week_bottles.iter().filter_map(|event| event.amount_ml).sum();
        volume_ml_text((total_ml as f64 / week_bottles.len() as f64).round() as i64, metric)
    };
    let bottle_hint = format!(
        "{} bottle feed{}",
        week_bottles.len(),
        if week_bottles.len() == 1 { "" } else { "s" }
    );

    let diapers_week = events
        .iter()
        .filter(|event| {
            event.kind == "diaper" && event.started_at >= week_start && event.started_at < week_end
        })
        .count() as f64;
    let avg_diapers = diapers_week / days as f64;

    let total_logs = events
        .iter()
        .filter(|event| event.started_at >= week_start && event.started_at < week_end)
        .count();

    let mut cards = Vec::new();
    if tracking.sleep {
        cards.push(InsightCard {
            label: "Ngủ TB / ngày".to_string(),
            value: format!("{avg_sleep_hours:.1}h"),
            hint: "7 ngày gần nhất".to_string(),
        });
        cards.push(InsightCard {
            label: "Giấc TB / ngày".to_string(),
            value: format!("{avg_naps:.1}"),
            hint: "Chỉ tính giấc ban ngày".to_string(),
        });
        cards.push(InsightCard {
            label: "Cửa sổ thức TB".to_string(),
            value: avg_wake,
            hint: "Từ giấc ngủ đã ghi".to_string(),
        });
    }
    if tracking.bottle {
        cards.push(InsightCard {
            label: "Bình TB".to_string(),
            value: avg_bottle,
            hint: bottle_hint,
        });
    }
    if tracking.diaper {
        cards.push(InsightCard {
            label: "Tã / ngày".to_string(),
            value: format!("{avg_diapers:.1}"),
            hint: "7 ngày gần nhất".to_string(),
        });
    }
    cards.push(InsightCard {
        label: "Bản ghi tuần này".to_string(),
        value: total_logs.to_string(),
        hint: "Tất cả, 7 ngày gần nhất".to_string(),
    });
    cards
}

// ---------------------------------------------------------------------------
// EASY routine (Eat → Activity → Sleep → You)
//
// Adapted from Tracy Hogg's Baby Whisperer and "Nuôi con không phải là cuộc
// chiến" (ch01). Cycle length follows the child's age: 3h (0–3 mo), 4h
// (3–8 mo), then the 2-3-4 (~7 mo) and 5-6 (13–18 mo) patterns. Only the
// daytime routine is modelled; night feeds are whatever the baby needs.
// ---------------------------------------------------------------------------

/// Length of one EASY cycle in seconds for a given age.
pub fn easy_cycle_secs(age_days: i64) -> i64 {
    if age_days < 90 {
        3 * 3600
    } else if age_days < 240 {
        4 * 3600
    } else if age_days < 400 {
        // 2-3-4: short morning wake, longer afternoon stretches.
        4 * 3600
    } else {
        5 * 3600
    }
}

/// Human label for the cycle, e.g. "EASY 3h" / "EASY 4h".
pub fn easy_cycle_label(age_days: i64) -> String {
    format!("EASY {}h", easy_cycle_secs(age_days) / 3600)
}

/// Target length of the "Chơi" step (awake time before the nap) in seconds.
/// Uses the same age table as the SweetSpot wake window so the two cards agree.
pub fn easy_activity_secs(age_days: i64) -> i64 {
    wake_window_minutes(age_days) * 60
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EasyPhase {
    Eat,
    Activity,
    Sleep,
    /// No feed or sleep logged yet today — can't place the baby in a cycle.
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct EasyStep {
    pub key: &'static str,
    pub title: &'static str,
    pub hint: String,
    pub done: bool,
    pub active: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct EasyView {
    pub cycle_label: String,
    pub phase: EasyPhase,
    pub headline: String,
    pub subline: String,
    pub steps: Vec<EasyStep>,
    /// How the current step was decided, shown as a footnote.
    pub source: String,
}

/// Most recent completed sleep's wake-up time, if any.
fn last_wake_up(events: &[Event], now: i64) -> Option<i64> {
    events
        .iter()
        .filter(|event| event.kind == "sleep")
        .filter_map(|event| event.ended_at)
        .filter(|end| *end <= now)
        .max()
}

/// Most recent feed that belongs to the current cycle: it started within a
/// few minutes before the last wake-up (a feed that ended in a nap) or any
/// time after it. Feeds from the previous cycle are deliberately ignored.
fn current_cycle_feed<'a>(events: &'a [Event], last_wake: Option<i64>, now: i64) -> Option<&'a Event> {
    let earliest = last_wake.map(|wake| wake - 10 * 60).unwrap_or(0);
    events
        .iter()
        .filter(|event| matches!(event.kind.as_str(), "nursing" | "bottle"))
        .filter(|event| event.started_at <= now && event.started_at >= earliest)
        .max_by_key(|event| event.started_at)
}

/// Whether a sleep is currently running (started, not yet ended).
fn is_asleep(events: &[Event], since: i64) -> bool {
    events
        .iter()
        .any(|event| event.kind == "sleep" && event.started_at >= since && event.ended_at.is_none())
}

/// The text shown for the current phase: a headline, a one-line explanation
/// and a footnote saying how the phase was decided.
struct PhaseText {
    phase: EasyPhase,
    headline: String,
    subline: String,
    source: String,
}

const CYCLE_INTRO: &str =
    "EASY là vòng lặp dậy → bú → chơi → ngủ. Ghi giấc đầu tiên để thẻ theo dõi.";

fn phase_unknown() -> PhaseText {
    PhaseText {
        phase: EasyPhase::Unknown,
        headline: "Ghi giấc ngủ để bắt đầu".to_string(),
        subline: CYCLE_INTRO.to_string(),
        source: "Đang chờ giấc ngủ.".to_string(),
    }
}

fn phase_no_feed(wake: i64, now: i64, offset: i32) -> PhaseText {
    let awake_for = now - wake;
    let (headline, subline) = if awake_for > 30 * 60 {
        (
            "Đến cữ bú".to_string(),
            format!(
                "Bé đã thức {} mà chưa ghi cữ bú.",
                format_duration_short(awake_for)
            ),
        )
    } else {
        (
            "Bú trước đã".to_string(),
            "Cho bú no ngay — cả chu kỳ phụ thuộc vào bữa no.".to_string(),
        )
    };
    PhaseText {
        phase: EasyPhase::Eat,
        headline,
        subline,
        source: format!("Bé dậy lúc {}.", format_time(wake, offset)),
    }
}

fn phase_after_feed(
    wake: i64,
    feed: &Event,
    activity: i64,
    cycle_label: &str,
    asleep: bool,
    now: i64,
    offset: i32,
) -> PhaseText {
    let feed_at = feed.started_at.max(wake);
    let awake_for = now - wake;
    let feed_is_open = feed.ended_at.is_none();

    if asleep {
        return PhaseText {
            phase: EasyPhase::Sleep,
            headline: "Đang ngủ".to_string(),
            subline: format!(
                "Bắt đầu {} · {} trong chu kỳ này.",
                format_time(wake, offset),
                format_duration_short(awake_for)
            ),
            source: format!("{cycle_label} cycle."),
        };
    }
    if feed_is_open && now - feed_at < 15 * 60 {
        return PhaseText {
            phase: EasyPhase::Eat,
            headline: "Đang bú".to_string(),
            subline: "Bú xong, ợ hơi và thay tã rồi mới chơi.".to_string(),
            source: format!("Bắt đầu bú lúc {}.", format_time(feed_at, offset)),
        };
    }
    let window = format!(
        "Thức {} · chu kỳ {}.",
        format_duration_short(activity),
        cycle_label
    );
    if awake_for < activity {
        return PhaseText {
            phase: EasyPhase::Activity,
            headline: "Đến giờ chơi".to_string(),
            subline: format!(
                "Chơi, nằm súp, đổi không gian. Đưa vào ngăn cách {} — ngủ khoảng {}.",
                format_duration_short(activity - awake_for),
                format_time(wake + activity, offset)
            ),
            source: window,
        };
    }
    PhaseText {
        phase: EasyPhase::Sleep,
        headline: "Sẵn sàng đi ngủ".to_string(),
        subline: format!(
            "Vừa qua cửa sổ thức {}. Để ý dấu hiệu buồn ngủ và đặt bé xuống khi còn bình tĩnh.",
            time_ago(wake + activity, now)
        ),
        source: window,
    }
}

fn classify_phase(
    age_days: i64,
    events: &[Event],
    now: i64,
    offset: i32,
) -> (PhaseText, Option<&Event>, Option<i64>) {
    let last_wake = last_wake_up(events, now);
    let feed = current_cycle_feed(events, last_wake, now);
    let text = match (last_wake, feed) {
        (None, _) => phase_unknown(),
        (Some(wake), None) => phase_no_feed(wake, now, offset),
        (Some(wake), Some(feed)) => phase_after_feed(
            wake,
            feed,
            easy_activity_secs(age_days),
            &easy_cycle_label(age_days),
            is_asleep(events, wake),
            now,
            offset,
        ),
    };
    (text, feed, last_wake)
}

fn easy_steps(
    phase: EasyPhase,
    feed: Option<&Event>,
    last_wake: Option<i64>,
    activity: i64,
    now: i64,
    offset: i32,
) -> Vec<EasyStep> {
    let has_eaten = feed.is_some();
    let activity_done = phase == EasyPhase::Sleep && has_eaten;
    let nap_target = last_wake.map(|wake| format_time(wake + activity, offset));

    vec![
        EasyStep {
            key: "eat",
            title: "Ăn",
            hint: feed
                .map(|event| {
                    format!(
                        "{} · {}",
                        format_time(event.started_at, offset),
                        time_ago(event.started_at, now)
                    )
                })
                .unwrap_or_else(|| "Bú no, không ăn vặt".to_string()),
            done: has_eaten,
            active: phase == EasyPhase::Eat,
        },
        EasyStep {
            key: "activity",
            title: "Chơi",
            hint: if has_eaten && last_wake.is_some() {
                format!("Cửa sổ {}", format_duration_short(activity))
            } else {
                "Chơi, nói chuyện, nằm súp".to_string()
            },
            done: activity_done,
            active: phase == EasyPhase::Activity,
        },
        EasyStep {
            key: "sleep",
            title: "Ngủ",
            hint: nap_target
                .map(|when| format!("Đặt xuống khoảng {when}"))
                .unwrap_or_else(|| "Đặt xuống khi lửng dửng nhưng còn thức".to_string()),
            done: false,
            active: phase == EasyPhase::Sleep,
        },
    ]
}

/// Builds the EASY card for the home page.
///
/// `events` are today's (and last night's) tracked events for the child,
/// in any order. The current phase is anchored on the last wake-up, since
/// that is the start of every EASY loop (wake → Eat → Activity → Sleep).
pub fn easy_view(age_days: i64, events: &[Event], now: i64, offset: i32) -> EasyView {
    let activity = easy_activity_secs(age_days);
    let (text, feed, last_wake) = classify_phase(age_days, events, now, offset);

    EasyView {
        cycle_label: easy_cycle_label(age_days),
        phase: text.phase,
        headline: text.headline,
        subline: text.subline,
        steps: easy_steps(text.phase, feed, last_wake, activity, now, offset),
        source: text.source,
    }
}

/// Guidance text for the Insights page: the EASY cycle for this age.
pub fn easy_guidance(age_days: i64) -> String {
    let cycle = easy_cycle_secs(age_days) / 3600;
    if age_days < 90 {
        format!(
            "EASY {cycle}h: bú → chơi → ngủ, lặp lại mỗi {cycle} giờ. Sơ sinh thường cần 5–8 cữ/ngày; hãy nhìn con chứ đừng nhìn đồng hồ."
        )
    } else if age_days < 240 {
        format!(
            "EASY {cycle}h: chu kỳ giãn ra {cycle} giờ. Để ý giấc ngắn lại và bú ít đi — đó là dấu hiệu bỏ bớt một giấc, chứ không phải bú dày hơn."
        )
    } else if age_days < 400 {
        "EASY 2-3-4: còn 2 giấc. Thức 2giờ → ngủ → thức 3giờ → ngủ → thức 3,5–4giờ → đêm.".to_string()
    } else {
        "EASY 5-6: một giấc trưa. Bỏ giấc sáng bằng cách kéo dài thời gian thức +30 phút mỗi ngày; không ngủ sau 16:00.".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sleep(id: i64, start: i64, end: Option<i64>) -> Event {
        Event {
            id,
            kind: "sleep".to_string(),
            started_at: start,
            ended_at: end,
            ..Default::default()
        }
    }

    #[test]
    fn time_ago_never_shows_zero_minutes() {
        assert_eq!(time_ago(1_000, 1_044), "vừa xong");
        assert_eq!(time_ago(1_000, 1_045), "1 phút trước");
        assert_eq!(time_ago(1_000, 1_059), "1 phút trước");
        assert_eq!(time_ago(1_000, 1_060), "1 phút trước");
    }

    #[test]
    fn when_label_shows_relative_time_for_today() {
        let now = parse_local_datetime("2026-12-17T10:00", 0).unwrap();
        let event = sleep(1, now - 5 * 60, Some(now));
        assert_eq!(when_label(&event, 0, now), "09:55 · 5 phút trước");
    }

    #[test]
    fn when_label_keeps_yesterday_without_relative_time() {
        let now = parse_local_datetime("2026-12-17T10:00", 0).unwrap();
        let event = sleep(1, now - 26 * 3600, Some(now - 25 * 3600));
        assert_eq!(when_label(&event, 0, now), "Hôm qua 08:00");
    }

    #[test]
    fn local_datetime_round_trips_with_offset() {
        // UTC-5: JS getTimezoneOffset() is +300.
        let ts = parse_local_datetime("2026-12-17T09:30", 300).unwrap();
        assert_eq!(format_local_input(ts, 300), "2026-12-17T09:30");
        assert_eq!(format_time(ts, 300), "09:30");
        // UTC+2: JS offset is -120.
        let ts = parse_local_datetime("2026-12-17T09:30", -120).unwrap();
        assert_eq!(format_local_input(ts, -120), "2026-12-17T09:30");
        assert_eq!(format_time(ts, -120), "09:30");
    }

    #[test]
    fn day_bounds_handle_offsets() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let (start, end) = day_bounds(date, 300);
        assert_eq!(end - start, 86400);
        assert_eq!(format_local_input(start, 300), "2026-12-17T00:00");
        assert_eq!(format_local_input(end, 300), "2026-12-18T00:00");
    }

    #[test]
    fn sweetspot_waits_after_a_completed_sleep() {
        let now = parse_local_datetime("2026-12-17T10:00", 0).unwrap();
        let last = sleep(1, now - 2 * 3600, Some(now - 3600));
        let view = sweetspot(150, &[last], None, now, 0);
        assert_eq!(view.status, "waiting");
        assert_eq!(view.headline, "Sau 1g 30p");
        assert!(view.subline.contains("Đến giờ ngủ trưa khoảng"));
    }

    #[test]
    fn sweetspot_opens_when_window_has_passed() {
        let now = parse_local_datetime("2026-12-17T15:00", 0).unwrap();
        let last = sleep(1, now - 4 * 3600, Some(now - 3 * 3600));
        let view = sweetspot(150, &[last], None, now, 0);
        assert_eq!(view.status, "open");
        assert_eq!(view.progress, 100);
    }

    #[test]
    fn sweetspot_shows_active_sleep() {
        let now = parse_local_datetime("2026-12-17T10:30", 0).unwrap();
        let active = sleep(1, now - 30 * 60, None);
        let view = sweetspot(150, &[active.clone()], Some(&active), now, 0);
        assert_eq!(view.status, "asleep");
        assert_eq!(view.headline, "Đã ngủ 30p");
    }

    #[test]
    fn sweetspot_needs_a_sleep() {
        let now = parse_local_datetime("2026-12-17T10:30", 0).unwrap();
        let view = sweetspot(150, &[], None, now, 0);
        assert_eq!(view.status, "none");
        assert!(view.subline.contains("Ghi một giấc ngủ"));
    }

    #[test]
    fn sweetspot_uses_custom_wake_window_override() {
        let now = parse_local_datetime("2026-12-17T10:00", 0).unwrap();
        let last = sleep(1, now - 2 * 3600, Some(now - 3600));
        // At 150 days the age default is 150m; this child's override is 90m.
        let view = sweetspot_with_window(150, &[last.clone()], None, now, 0, Some(90));
        assert_eq!(view.status, "waiting");
        assert_eq!(view.headline, "Sau 30 phút");
        assert_eq!(view.typical_window, "1g 30p");
        assert_eq!(view.window_label, "Thời gian thức tùy chỉnh");
        assert!(view.detail.contains("thời gian thức tùy chỉnh"));

        // Without an override the age-based default stays unchanged.
        let default = sweetspot_with_window(150, &[last], None, now, 0, None);
        assert_eq!(default.headline, "Sau 1g 30p");
        assert_eq!(default.window_label, "Thời gian thức điển hình");
        assert!(default.detail.contains("chỉ theo tuổi"));
    }

    #[test]
    fn sleep_plan_validation_accepts_and_rejects_bounds() {
        let plan = parse_sleep_plan("12", "10.5", "120").unwrap();
        assert_eq!(plan.day_goal_minutes, Some(720));
        assert_eq!(plan.night_goal_minutes, Some(630));
        assert_eq!(plan.wake_window_override_minutes, Some(120));
        assert_eq!(parse_sleep_plan("", "  ", "").unwrap(), SleepPlan::default());
        assert!(parse_sleep_plan("0", "", "").is_err());
        assert!(parse_sleep_plan("25", "", "").is_err());
        assert!(parse_sleep_plan("abc", "", "").is_err());
        assert!(parse_sleep_plan("", "24", "").is_ok());
        assert!(parse_sleep_plan("", "", "10").is_err());
        assert!(parse_sleep_plan("", "", "721").is_err());
        assert!(parse_sleep_plan("", "", "150.5").is_err());
    }

    #[test]
    fn sleep_plan_form_shows_default_and_custom_state() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let mut child = Child {
            id: 1,
            family_id: 1,
            name: "Berry".to_string(),
            birth_date: "2026-12-01".to_string(),
            sleep_goal_day_minutes: None,
            sleep_goal_night_minutes: None,
            wake_window_override_minutes: None,
        };
        let default = sleep_plan_form(&child, today);
        assert_eq!(default.status_label, "Dùng mặc định theo tuổi");
        assert!(default.day_goal_hours.is_empty());
        assert!(default.wake_window_minutes.is_empty());
        assert_eq!(default.default_wake_window, "45p");

        child.sleep_goal_day_minutes = Some(720);
        child.sleep_goal_night_minutes = Some(600);
        child.wake_window_override_minutes = Some(120);
        let custom = sleep_plan_form(&child, today);
        assert_eq!(custom.status_label, "Kế hoạch giấc ngủ riêng");
        assert_eq!(custom.day_goal_hours, "12");
        assert_eq!(custom.night_goal_hours, "10");
        assert_eq!(custom.wake_window_minutes, "120");
        assert_eq!(
            custom.summary,
            "Tùy chỉnh: mục tiêu ngày 12g · mục tiêu đêm 10g · cửa sổ thức 2g."
        );
    }

    #[test]
    fn day_night_split_and_goal_line() {
        let day_start = parse_local_datetime("2026-12-17T00:00", 0).unwrap();
        let at = |hour: u32| {
            parse_local_datetime(&format!("2026-12-17T{hour:02}:00"), 0).unwrap()
        };
        let events = vec![
            sleep(1, day_start + 3600, Some(at(6))),
            sleep(2, at(9), Some(at(11))),
            sleep(3, at(20), Some(at(22))),
        ];
        let (day, night) = day_night_sleep_secs(&events, day_start, at(23));
        assert_eq!(day, 7200);
        assert_eq!(night, 5 * 3600 + 7200);

        let mut child = Child {
            id: 1,
            family_id: 1,
            name: "Berry".to_string(),
            birth_date: "2026-12-01".to_string(),
            sleep_goal_day_minutes: Some(180),
            sleep_goal_night_minutes: Some(600),
            wake_window_override_minutes: None,
        };
        assert_eq!(
            sleep_goal_line(&child, day, night).as_deref(),
            Some("Ngủ ngày 2g / mục tiêu 3g · Ngủ đêm 7g / mục tiêu 10g")
        );
        child.sleep_goal_day_minutes = None;
        child.sleep_goal_night_minutes = None;
        assert_eq!(sleep_goal_line(&child, day, night), None);
    }

    #[test]
    fn units_convert_between_systems() {
        assert_eq!(input_volume_to_ml(4.0, false), 118);
        assert_eq!(volume_ml_text(118, false), "4 oz");
        assert_eq!(volume_ml_text(120, true), "120 ml");
        assert_eq!(weight_text(6350, true), "6.35 kg");
        assert!(temperature_text(37.0, false).starts_with("98.6"));
    }

    #[test]
    fn tracking_flags_reflect_chosen_kinds() {
        let flags = TrackingFlags::from_kinds(&[
            "nursing".to_string(),
            "bottle".to_string(),
            "diaper".to_string(),
        ]);
        assert!(flags.nursing && flags.bottle && flags.diaper);
        assert!(!flags.sleep && !flags.pumping);
        assert!(flags.feeds && flags.any && !flags.other);
        assert!(flags.contains("activity"));
        assert!(!flags.contains("sleep"));
        assert!(!TrackingFlags::default().any);
    }

    #[test]
    fn tracking_filters_events_to_chosen_kinds() {
        let flags = TrackingFlags::from_kinds(&["bottle".to_string()]);
        let events = vec![
            sleep(1, 100, Some(200)),
            Event {
                id: 2,
                kind: "bottle".to_string(),
                started_at: 150,
                ..Default::default()
            },
            Event {
                id: 3,
                kind: "activity".to_string(),
                started_at: 160,
                ..Default::default()
            },
        ];
        let kept = filter_tracked_events(&events, &flags);
        assert_eq!(
            kept.iter().map(|event| event.id).collect::<Vec<_>>(),
            vec![2, 3]
        );
    }

    #[test]
    fn timeline_only_includes_tracked_lanes() {
        let now = parse_local_datetime("2026-12-17T12:00", 0).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let (start, end) = day_bounds(date, 0);
        let events = vec![sleep(1, start + 3600, Some(start + 7200))];
        let flags = TrackingFlags::from_kinds(&["bottle".to_string()]);
        let lanes = build_timeline(&events, start, end, now, false, 0, &flags);
        assert!(lanes.iter().all(|lane| lane.name != "Ngủ"));
        let flags = TrackingFlags::from_kinds(&["sleep".to_string()]);
        let lanes = build_timeline(&events, start, end, now, false, 0, &flags);
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].name, "Ngủ");
    }

    #[test]
    fn insight_cards_skip_untracked_kinds() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let now = parse_local_datetime("2026-12-17T12:00", 0).unwrap();
        let flags = TrackingFlags::from_kinds(&["diaper".to_string()]);
        let cards = build_insight_cards(&[], today, 0, now, false, &flags);
        let labels: Vec<&str> = cards.iter().map(|card| card.label.as_str()).collect();
        assert_eq!(labels, vec!["Tã / ngày", "Bản ghi tuần này"]);
    }

    #[test]
    fn insight_cards_include_sleep_that_started_before_week_but_overlaps() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let now = parse_local_datetime("2026-12-17T12:00", 0).unwrap();
        let week_start = day_bounds(today - Duration::days(6), 0).0; // 2026-12-11 00:00Z
        // Started 4 days before the week window and ended 2 hours into the first week day.
        let events = vec![sleep(1, week_start - 4 * 86400, Some(week_start + 2 * 3600))];
        let flags = TrackingFlags::from_kinds(&[
            "sleep".to_string(),
            "nursing".to_string(),
            "bottle".to_string(),
            "diaper".to_string(),
            "pumping".to_string(),
            "solids".to_string(),
            "growth".to_string(),
            "medicine".to_string(),
            "temperature".to_string(),
            "milestone".to_string(),
        ]);
        let cards = build_insight_cards(&events, today, 0, now, false, &flags);
        let sleep_card = cards.iter().find(|card| card.label == "Ngủ TB / ngày").unwrap();
        // 2 hours overlapped into the 7-day window => 2/7 = 0.2857h/day
        assert_eq!(sleep_card.value, "0.3h");
    }

    #[test]
    fn csv_export_escapes_fields_and_includes_utc_times() {
        let event = Event {
            id: 1,
            kind: "bottle".to_string(),
            started_at: parse_local_datetime("2026-12-17T09:30", 300).unwrap(),
            amount_ml: Some(120),
            note: Some("drank \"all\", then burped\nwell".to_string()),
            created_by_name: "Sam".to_string(),
            ..Default::default()
        };
        let csv = events_csv(&[event], 300, true);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(
            lines[0],
            "Ngày,Giờ,Loại,Tiêu đề,Tóm tắt,Ghi chú,Người chăm,Bắt đầu (UTC),Kết thúc (UTC)"
        );
        assert!(lines[1].starts_with("2026-12-17,09:30,bottle,Bú bình,120 ml,"));
        // The quoted note keeps its comma, doubled quotes and newline.
        assert_eq!(
            csv,
            "Ngày,Giờ,Loại,Tiêu đề,Tóm tắt,Ghi chú,Người chăm,Bắt đầu (UTC),Kết thúc (UTC)\n\
             2026-12-17,09:30,bottle,Bú bình,120 ml,\"drank \"\"all\"\", then burped\nwell\",Sam,2026-12-17T14:30:00Z,\n"
        );
    }

    #[test]
    fn csv_export_has_only_a_header_with_no_events() {
        let csv = events_csv(&[], 0, false);
        assert_eq!(
            csv,
            "Ngày,Giờ,Loại,Tiêu đề,Tóm tắt,Ghi chú,Người chăm,Bắt đầu (UTC),Kết thúc (UTC)\n"
        );
    }

    #[test]
    fn growth_summary_tracks_latest_measurement_and_change() {
        let day = |d: u32| parse_local_datetime(&format!("2026-12-{d:02}T09:00"), 0).unwrap();
        let events = vec![
            Event {
                id: 2,
                kind: "growth".to_string(),
                started_at: day(20),
                weight_g: Some(6500),
                height_mm: Some(640),
                ..Default::default()
            },
            Event {
                id: 1,
                kind: "growth".to_string(),
                started_at: day(10),
                weight_g: Some(6000),
                ..Default::default()
            },
        ];
        let summary = growth_summary(&events, true, 0);
        assert_eq!(summary.metrics.len(), 2);
        assert_eq!(summary.metrics[0].label, "Cân nặng");
        assert_eq!(summary.metrics[0].value, "6.50 kg");
        assert_eq!(summary.metrics[0].change, "+0.50 kg từ Dec 10");
        assert_eq!(summary.metrics[1].label, "Chiều cao");
        assert_eq!(summary.metrics[1].change, "Lần đo đầu");

        let imperial = growth_summary(&events, false, 0);
        assert_eq!(imperial.metrics[0].value, "14.3 lb");
        assert_eq!(imperial.metrics[0].change, "+1.1 lb từ Dec 10");

        let unchanged = vec![
            Event {
                id: 4,
                kind: "growth".to_string(),
                started_at: day(21),
                weight_g: Some(6500),
                ..Default::default()
            },
            events[0].clone(),
        ];
        assert_eq!(
            growth_summary(&unchanged, true, 0).metrics[0].change,
            "Không đổi từ Dec 20"
        );
        assert!(growth_summary(&[], true, 0).metrics.is_empty());
    }

    #[test]
    fn growth_charts_scale_points_by_date_and_value() {
        let day = |d: u32| parse_local_datetime(&format!("2026-12-{d:02}T09:00"), 0).unwrap();
        let events = vec![
            Event {
                id: 3,
                kind: "growth".to_string(),
                started_at: day(30),
                weight_g: Some(7000),
                ..Default::default()
            },
            Event {
                id: 1,
                kind: "growth".to_string(),
                started_at: day(10),
                weight_g: Some(6000),
                height_mm: Some(640),
                ..Default::default()
            },
            Event {
                id: 2,
                kind: "growth".to_string(),
                started_at: day(20),
                weight_g: Some(6500),
                ..Default::default()
            },
        ];
        let summary = growth_summary(&events, true, 0);
        assert_eq!(summary.charts.len(), 2);
        let weight = &summary.charts[0];
        assert_eq!(weight.kind, "weight");
        assert_eq!(weight.label, "Cân nặng");
        assert_eq!(weight.count, 3);
        assert_eq!(weight.latest, "7.00 kg");
        assert_eq!(weight.first_date, "Dec 10");
        assert_eq!(weight.last_date, "Dec 30");
        // Oldest first, dates left to right, larger weight higher up.
        assert_eq!(weight.points[0].date_label, "Dec 10, 2026");
        assert_eq!(weight.points[0].value, "6.00 kg");
        assert_eq!(weight.points[0].tooltip, "Dec 10, 2026 · 6.00 kg");
        assert!(weight.points[0].cx < weight.points[1].cx);
        assert!(weight.points[1].cx < weight.points[2].cx);
        assert!(weight.points[0].cy > weight.points[1].cy);
        assert!(weight.points[1].cy > weight.points[2].cy);
        assert_eq!(weight.polyline.split(' ').count(), 3);
        // A single measurement has a point but no line.
        let height = &summary.charts[1];
        assert_eq!(height.kind, "height");
        assert_eq!(height.count, 1);
        assert!(height.polyline.is_empty());
        assert_eq!(height.points[0].cx, 160.0);

        let imperial = growth_summary(&events, false, 0);
        assert_eq!(imperial.charts[0].latest, "15.4 lb");
        assert_eq!(
            imperial.charts[0].points[0].tooltip,
            "Dec 10, 2026 · 13.2 lb"
        );
        assert!(growth_summary(&[], true, 0).charts.is_empty());
    }

    #[test]
    fn age_label_covers_stages() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(age_label("2026-12-17", today), "Sinh hôm nay");
        assert_eq!(age_label("2026-12-10", today), "7 ngày tuổi");
        assert_eq!(age_label("2026-12-03", today), "2 tuần tuổi");
        assert_eq!(age_label("2026-08-17", today), "4 tháng tuổi");
        assert!(age_label("2024-12-17", today).contains("2 tuổi"));
    }

    #[test]
    fn today_summary_sleep_hint_counts_sleep_logs() {
        let day_start = 1_700_000_000;
        let day_end = day_start + 86_400;
        let now = day_end;
        let events = vec![
            Event {
                id: 1,
                kind: "sleep".to_string(),
                started_at: day_start + 3600,
                ended_at: Some(day_start + 7200),
                ..Default::default()
            },
            Event {
                id: 2,
                kind: "sleep".to_string(),
                started_at: day_start + 10_800,
                ended_at: Some(day_start + 12_600),
                ..Default::default()
            },
            Event {
                id: 3,
                kind: "bottle".to_string(),
                started_at: day_start + 4000,
                amount_ml: Some(120),
                ..Default::default()
            },
        ];
        let summary = today_summary(&events, day_start, day_end, now, true);
        assert_eq!(summary.sleep, "1g 30p");
        assert!(summary.sleep_hint.starts_with("2 giấc"));
        assert!(summary.sleep_hint.contains("dài nhất 1g"));
        assert!(summary.sleep_hint.contains("gần nhất "));

        let one = today_summary(&events[..1], day_start, day_end, now, true);
        assert!(one.sleep_hint.starts_with("1 giấc"));
        assert!(one.sleep_hint.contains("dài nhất 1g"));
        assert!(one.sleep_hint.contains("gần nhất "));

        let none = today_summary(&[], day_start, day_end, now, true);
        assert_eq!(none.sleep, "0p");
        assert_eq!(none.sleep_hint, "chưa có giấc nào");
    }

    #[test]
    fn longest_sleep_secs_in_range_picks_longest_overlap() {
        let day_start = 1_700_000_000;
        let day_end = day_start + 86_400;
        let now = day_end;
        let events = vec![
            Event {
                id: 1,
                kind: "sleep".to_string(),
                started_at: day_start + 3600,
                ended_at: Some(day_start + 7200), // 1h
                ..Default::default()
            },
            Event {
                id: 2,
                kind: "sleep".to_string(),
                started_at: day_start + 10_800,
                ended_at: Some(day_start + 16_200), // 1h 30m
                ..Default::default()
            },
            Event {
                id: 3,
                kind: "sleep".to_string(),
                // crosses day end: only 30m counts in range
                started_at: day_end - 1800,
                ended_at: Some(day_end + 1800),
                ..Default::default()
            },
        ];
        assert_eq!(longest_sleep_secs_in_range(&events, day_start, day_end, now), 5400);
        assert_eq!(longest_sleep_secs_in_range(&[], day_start, day_end, now), 0);
    }

    #[test]
    fn today_summary_text_includes_tracked_categories() {
        let summary = TodaySummary {
            sleep: "2g 30p".to_string(),
            sleep_hint: "2 giấc".to_string(),
            feeds: "3".to_string(),
            feeds_hint: "tổng 120 ml".to_string(),
            diapers: "2".to_string(),
            diapers_hint: "1 tiễu, 1 ỉa".to_string(),
            pumping: "60 ml".to_string(),
            pumping_hint: "1 buổi".to_string(),
            solids: "2".to_string(),
            solids_hint: "2 bữa".to_string(),
            medicines: "1".to_string(),
            medicines_hint: "1 liều".to_string(),
            temperature: "98.6°F".to_string(),
            temperature_hint: "1 lần đo · gần nhất 1giờ trước".to_string(),
        };
        let tracking = TrackingFlags::from_kinds(&[
            "sleep".to_string(),
            "bottle".to_string(),
            "diaper".to_string(),
            "solids".to_string(),
        ]);
        let text = today_summary_text("Berry", "Friday, December 25", &summary, &tracking);
        assert!(text.contains("Berry — Hôm nay (Friday, December 25)"));
        assert!(text.contains("Ngủ: 2g 30p (2 giấc)"));
        assert!(text.contains("Bú: 3 (tổng 120 ml)"));
        assert!(text.contains("Tã: 2 (1 tiễu, 1 ỉa)"));
        assert!(text.contains("Ăn dặm: 2 (2 bữa)"));
        assert!(!text.contains("Hút sữa"));
        assert!(!text.contains("Thuốc"));
        assert!(!text.contains("Nhiệt độ"));
    }

    #[test]
    fn today_summary_breaks_down_feeds_and_diapers() {
        let day_start = 1_000_000;
        let day_end = day_start + 86_400;
        let now = day_start + 3_600;
        let events = vec![
            Event {
                id: 1,
                kind: "nursing".to_string(),
                started_at: day_start + 600,
                ..Default::default()
            },
            Event {
                id: 2,
                kind: "bottle".to_string(),
                started_at: day_start + 1_200,
                amount_ml: Some(120),
                ..Default::default()
            },
            Event {
                id: 3,
                kind: "bottle".to_string(),
                started_at: day_start + 1_800,
                amount_ml: Some(60),
                ..Default::default()
            },
            Event {
                id: 4,
                kind: "diaper".to_string(),
                started_at: day_start + 900,
                subtype: Some("wet".to_string()),
                ..Default::default()
            },
            Event {
                id: 5,
                kind: "diaper".to_string(),
                started_at: day_start + 2_400,
                subtype: Some("dirty".to_string()),
                ..Default::default()
            },
        ];

        let summary = today_summary(&events, day_start, day_end, now, true);
        assert_eq!(summary.feeds, "3");
        assert_eq!(
            summary.feeds_hint,
            "1 lần bú mẹ · 2 bình · 180 ml · gần nhất 30 phút trước"
        );
        assert_eq!(summary.diapers, "2");
        assert_eq!(summary.diapers_hint, "1 tiễu · 1 ỉa · gần nhất 20 phút trước");
    }

    #[test]
    fn today_summary_counts_solids_and_medicines() {
        let day_start = 1_000_000;
        let day_end = day_start + 86_400;
        let now = day_start + 3_600;
        let events = vec![
            Event {
                id: 1,
                kind: "solids".to_string(),
                started_at: day_start + 600,
                label: Some("Banana".to_string()),
                ..Default::default()
            },
            Event {
                id: 2,
                kind: "solids".to_string(),
                started_at: day_start + 1_200,
                label: Some("Oats".to_string()),
                ..Default::default()
            },
            Event {
                id: 3,
                kind: "medicine".to_string(),
                started_at: day_start + 1_800,
                label: Some("Vitamin D".to_string()),
                ..Default::default()
            },
            Event {
                id: 4,
                kind: "solids".to_string(),
                started_at: day_start - 10, // previous day, should not count
                label: Some("Old".to_string()),
                ..Default::default()
            },
        ];

        let summary = today_summary(&events, day_start, day_end, now, true);
        assert_eq!(summary.solids, "2");
        assert_eq!(summary.solids_hint, "2 bữa · gần nhất 40 phút trước");
        assert_eq!(summary.medicines, "1");
        assert_eq!(summary.medicines_hint, "1 liều · gần nhất 30 phút trước");
    }

    #[test]
    fn today_summary_includes_temperature_latest() {
        let day_start = 1_000_000;
        let day_end = day_start + 86_400;
        let now = day_start + 7_200;
        let events = vec![
            Event {
                id: 1,
                kind: "temperature".to_string(),
                started_at: day_start + 600,
                temperature_c: Some(37.0),
                ..Default::default()
            },
            Event {
                id: 2,
                kind: "temperature".to_string(),
                started_at: day_start + 3_600,
                temperature_c: Some(38.2),
                ..Default::default()
            },
            Event {
                id: 3,
                kind: "temperature".to_string(),
                started_at: day_start - 10, // previous day
                temperature_c: Some(36.8),
                ..Default::default()
            },
        ];

        let summary = today_summary(&events, day_start, day_end, now, false);
        assert_eq!(summary.temperature, "100.8°F");
        assert!(summary.temperature_hint.contains("2 lần đo"));
        assert!(summary.temperature_hint.contains("gần nhất 1giờ trước"));

        let metric = today_summary(&events, day_start, day_end, now, true);
        assert_eq!(metric.temperature, "38.2°C");

        let none = today_summary(&[], day_start, day_end, now, true);
        assert_eq!(none.temperature, "--");
        assert_eq!(none.temperature_hint, "chưa đo");
    }

    #[test]
    fn format_minutes_short_handles_zero_and_hours() {
        assert_eq!(format_minutes_short(0), "0p");
        assert_eq!(format_minutes_short(1), "1p");
        assert_eq!(format_minutes_short(59), "59p");
        assert_eq!(format_minutes_short(60), "1g");
        assert_eq!(format_minutes_short(61), "1g 1p");
        assert_eq!(format_minutes_short(130), "2g 10p");
        assert_eq!(format_minutes_short(-5), "0p");
    }

    #[test]
    fn events_for_day_keeps_midnight_crossing_nursing_on_start_day() {
        let day1_start = 1_700_000_000;
        let day2_start = day1_start + 86_400;
        let day3_start = day2_start + 86_400;
        let now = day3_start;
        let nursing = Event {
            id: 1,
            kind: "nursing".to_string(),
            started_at: day2_start - 600, // 11:50 PM previous day
            ended_at: Some(day2_start + 600), // 12:10 AM next day
            left_minutes: Some(10),
            right_minutes: Some(10),
            ..Default::default()
        };
        let day1 = events_for_day(std::slice::from_ref(&nursing), day1_start, day2_start, now);
        let day2 = events_for_day(std::slice::from_ref(&nursing), day2_start, day3_start, now);

        assert_eq!(day1.len(), 1, "nursing should appear on the day it started");
        assert!(day2.is_empty(), "nursing should not be duplicated onto the next day");
    }

    // ---- EASY ---------------------------------------------------------------

    fn feed(id: i64, start: i64, end: Option<i64>) -> Event {
        Event {
            id,
            kind: "bottle".to_string(),
            started_at: start,
            ended_at: end,
            amount_ml: Some(120),
            ..Default::default()
        }
    }

    #[test]
    fn easy_cycle_follows_age() {
        assert_eq!(easy_cycle_secs(0), 3 * 3600);
        assert_eq!(easy_cycle_secs(89), 3 * 3600);
        assert_eq!(easy_cycle_secs(90), 4 * 3600);
        assert_eq!(easy_cycle_secs(239), 4 * 3600);
        assert_eq!(easy_cycle_label(10), "EASY 3h");
        assert_eq!(easy_cycle_label(200), "EASY 4h");
    }

    #[test]
    fn easy_unknown_without_sleep() {
        let now = 1_000_000;
        let view = easy_view(40, &[], now, 0);
        assert_eq!(view.phase, EasyPhase::Unknown);
        assert!(view.headline.contains("Ghi giấc ngủ"));
    }

    #[test]
    fn easy_wake_without_feed_is_eat() {
        let now = 1_000_000;
        let woke = now - 5 * 60;
        let events = vec![sleep(1, woke - 3600, Some(woke))];
        let view = easy_view(40, &events, now, 0);
        assert_eq!(view.phase, EasyPhase::Eat);
        assert!(view.headline.contains("Bú trước đã"));
        assert!(!view.steps[0].done, "eat is not done yet");
    }

    #[test]
    fn easy_after_feed_is_activity_until_window_passes() {
        let now = 1_000_000;
        let woke = now - 30 * 60; // 30 min ago
        let fed_at = woke + 5 * 60;
        let events = vec![sleep(1, woke - 3600, Some(woke)), feed(2, fed_at, Some(fed_at + 20 * 60))];
        let view = easy_view(40, &events, now, 0); // window 75 min at 40 days
        assert_eq!(view.phase, EasyPhase::Activity);
        assert!(view.steps[0].done, "eat is done");
        assert!(view.steps[1].active);
        assert!(view.subline.contains("45p"), "should show remaining window, got: {}", view.subline);
    }

    #[test]
    fn easy_past_window_is_sleep() {
        let now = 1_000_000;
        let woke = now - 80 * 60; // past the 75-min window
        let fed_at = woke + 5 * 60;
        let events = vec![sleep(1, woke - 3600, Some(woke)), feed(2, fed_at, Some(fed_at + 20 * 60))];
        let view = easy_view(40, &events, now, 0);
        assert_eq!(view.phase, EasyPhase::Sleep);
        assert!(view.headline.contains("Sẵn sàng đi ngủ"));
        assert!(view.steps[1].done, "activity is done");
        assert!(view.steps[2].active);
    }

    #[test]
    fn easy_ignores_feed_from_before_wake() {
        let now = 1_000_000;
        let woke = now - 10 * 60;
        // A feed 2 hours before the wake-up must not count as this cycle's Eat.
        let events = vec![sleep(1, woke - 3600, Some(woke)), feed(2, woke - 2 * 3600, Some(woke - 2 * 3600 + 900))];
        let view = easy_view(40, &events, now, 0);
        assert_eq!(view.phase, EasyPhase::Eat);
        assert!(!view.steps[0].done);
    }

    #[test]
    fn easy_open_sleep_is_sleep_phase() {
        let now = 1_000_000;
        let woke = now - 90 * 60;
        let fed_at = woke + 5 * 60;
        let events = vec![
            sleep(1, woke - 3600, Some(woke)),
            feed(2, fed_at, Some(fed_at + 20 * 60)),
            sleep(3, now - 10 * 60, None), // open sleep, still running
        ];
        let view = easy_view(40, &events, now, 0);
        assert_eq!(view.phase, EasyPhase::Sleep);
        assert!(view.headline.contains("Đang ngủ"));
    }

    #[test]
    fn easy_guidance_mentions_cycle() {
        assert!(easy_guidance(10).contains("EASY 3h"));
        assert!(easy_guidance(200).contains("EASY 4h"));
        assert!(easy_guidance(300).contains("2-3-4"));
        assert!(easy_guidance(500).contains("5-6"));
    }
}

