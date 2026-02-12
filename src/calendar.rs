use std::collections::HashMap;

use crate::errors::{PrCheckerError, Result};

/// Fetch a calendar URL and return the raw body.
pub fn get_cal(url: &str) -> Result<String> {
    if !url.starts_with("https://") {
        return Err(PrCheckerError::Config(format!(
            "Insecure protocol for URL: {url}"
        )));
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent("canada-presence-calculator/0.1.0")
        .build()?;
    let response = client.get(url).send()?;
    let status = response.status();
    let body = response.text()?;
    if !status.is_success() {
        let preview: String = body.chars().take(200).collect();
        return Err(PrCheckerError::Parse(format!(
            "HTTP request failed with status {} for URL {}. Body: {}",
            status, url, preview
        )));
    }
    Ok(body)
}

/// Split a calendar body into raw event maps.
pub fn split_events(body: &str) -> Result<Vec<HashMap<String, String>>> {
    let mut events = Vec::new();
    let mut in_event = false;
    let mut current_lines: Vec<String> = Vec::new();

    for raw_line in body.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line == "BEGIN:VEVENT" {
            in_event = true;
            current_lines.clear();
            continue;
        }
        if line == "END:VEVENT" {
            in_event = false;
            let event = cal_to_dict(&current_lines)?;
            events.push(event);
            continue;
        }
        if in_event {
            current_lines.push(line.to_string());
        }
    }

    if events.is_empty() {
        let preview: String = body.chars().take(500).collect();
        return Err(PrCheckerError::Parse(format!(
            "no events found in body: {preview}"
        )));
    }

    Ok(events)
}

/// Convert raw calendar lines into a key-value map.
fn cal_to_dict(lines: &[String]) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();

    for line in lines {
        let mut parts = line.splitn(2, ':');
        let key = match parts.next() {
            Some(value) => value,
            None => continue,
        };
        let value = match parts.next() {
            Some(value) => value,
            None => continue,
        };

        if matches!(key, "BEGIN" | "END" | "STATUS" | "SEQUENCE") {
            continue;
        }
        map.insert(key.to_string(), value.to_string());
    }

    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_cal_rejects_insecure_url() {
        let err = get_cal("http://example.com/cal.ics").expect_err("should fail");
        match err {
            PrCheckerError::Config(message) => {
                assert!(message.contains("Insecure protocol"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn split_events_parses_event_blocks() {
        let body = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:YYZ\\;YVR\nSTATUS:CONFIRMED\nSEQUENCE:0\nDTSTART;TZID=America/Toronto:20240101T000000\nDTEND;TZID=America/Toronto:20240102T000000\nEND:VEVENT\nEND:VCALENDAR";
        let events = split_events(body).expect("events parsed");
        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.get("SUMMARY").map(String::as_str), Some("YYZ\\;YVR"));
        assert!(!event.contains_key("STATUS"));
        assert!(!event.contains_key("SEQUENCE"));
    }

    #[test]
    fn split_events_errors_when_no_events() {
        let body = "BEGIN:VCALENDAR\nEND:VCALENDAR";
        let err = split_events(body).expect_err("should fail");
        match err {
            PrCheckerError::Parse(message) => {
                assert!(message.contains("no events found"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }
}
