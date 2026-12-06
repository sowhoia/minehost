//! Инвайт-коды: EndpointTicket с префиксом mh:.
use anyhow::{Context, Result};
use iroh::EndpointAddr;
use iroh_tickets::endpoint::EndpointTicket;

const PREFIX: &str = "mh:";
const LINK_PREFIX: &str = "minehost://join/";

const TRAILING_PUNCT: &[char] = &['.', ',', ';', ':', '!', '?', ')', '\'', '"', '`', '>', ']', '}'];
const LEADING_WRAP: &[char] = &['<', '(', '\'', '"', '`', '[', '{'];

pub fn encode(addr: &EndpointAddr) -> String {
    format!("{PREFIX}{}", EndpointTicket::new(addr.clone()))
}

/// Кликабельная ссылка для мессенджеров (deep link).
pub fn encode_link(addr: &EndpointAddr) -> String {
    format!("{LINK_PREFIX}{}", encode(addr))
}

fn try_parse_ticket(raw: &str) -> Option<EndpointAddr> {
    let cleaned = raw.trim().trim_start_matches(LEADING_WRAP).trim_end_matches(TRAILING_PUNCT);
    let cleaned = cleaned.strip_prefix(LINK_PREFIX).unwrap_or(cleaned);
    let cleaned = cleaned.strip_prefix(PREFIX).unwrap_or(cleaned);
    let cleaned = cleaned.trim_end_matches(TRAILING_PUNCT);
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<EndpointTicket>().ok().map(|t| t.endpoint_addr().clone())
}

fn extract_after<'a>(s: &'a str, needle: &'static str) -> impl Iterator<Item = &'a str> {
    s.match_indices(needle).map(move |(idx, _)| {
        let rest = &s[idx + needle.len()..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        &rest[..end]
    })
}

pub fn decode(code: &str) -> Result<EndpointAddr> {
    for candidate in extract_after(code, LINK_PREFIX) {
        if let Some(addr) = try_parse_ticket(candidate) {
            return Ok(addr);
        }
    }
    for candidate in extract_after(code, PREFIX) {
        if let Some(addr) = try_parse_ticket(candidate) {
            return Ok(addr);
        }
    }
    if let Some(addr) = try_parse_ticket(code) {
        return Ok(addr);
    }
    let raw = code.trim();
    let raw = raw.strip_prefix(LINK_PREFIX).unwrap_or(raw);
    let raw = raw.strip_prefix(PREFIX).unwrap_or(raw);
    let ticket: EndpointTicket = raw.parse().context("код приглашения недействителен")?;
    Ok(ticket.endpoint_addr().clone())
}
