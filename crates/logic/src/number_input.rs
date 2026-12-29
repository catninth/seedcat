#[derive(Clone, Copy)]
pub struct NumberRules {
    pub scale: f64,
    pub decimals: usize,
    pub min: f64,
    pub max: Option<f64>,
    pub required: bool,
}

const PLAIN: NumberRules = NumberRules { scale: 1.0, decimals: 0, min: 0.0, max: None, required: false };
const LARGEST: f64 = 9_007_199_254_740_991.0;

pub const RATE: NumberRules = NumberRules { scale: 1024.0, min: 1.0, ..PLAIN };
pub const PORT: NumberRules = NumberRules { min: 1.0, max: Some(65_535.0), required: true, ..PLAIN };
pub const ACTIVE_LIMIT: NumberRules = NumberRules { min: 1.0, ..PLAIN };
pub const SEED_RATIO: NumberRules = NumberRules { decimals: 2, min: 0.01, required: true, ..PLAIN };
pub const SEED_HOURS: NumberRules = NumberRules { min: 1.0, scale: 60.0, required: true, ..PLAIN };

fn range_message(rules: &NumberRules) -> String {
    let kind = if rules.decimals > 0 { "számot" } else { "egész számot" };
    match rules.max {
        Some(max) => format!("{} és {max} közötti {kind} adj meg.", rules.min),
        None => format!("Legalább {} értékű {kind} adj meg.", rules.min.to_string().replace('.', ",")),
    }
}

fn is_number(text: &str, decimals: bool) -> bool {
    let (whole, fraction) = text.split_once(['.', ',']).map_or((text, None), |(whole, fraction)| (whole, Some(fraction)));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    !whole.is_empty() && digits(whole) && fraction.is_none_or(|fraction| decimals && digits(fraction))
}

pub fn parse_number(text: &str, rules: &NumberRules) -> Result<Option<f64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return if rules.required { Err(range_message(rules)) } else { Ok(None) };
    }
    let parsed = if is_number(text, rules.decimals > 0) { text.replace(',', ".").parse::<f64>().ok() } else { None };
    let value = parsed.filter(|value| (rules.min..=rules.max.unwrap_or(LARGEST)).contains(value)).ok_or_else(|| range_message(rules))?;
    let digits = 10_f64.powi(rules.decimals as i32);
    Ok(Some(if rules.scale == 1.0 { (value * digits).round() / digits } else { (value * rules.scale).round() }))
}

pub fn number_text(value: Option<f64>, rules: &NumberRules) -> String {
    let Some(value) = value else { return String::new() };
    let text = format!("{:.*}", rules.decimals, value / rules.scale);
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    text.replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_limit_means_no_limit_while_a_required_number_refuses_it() {
        assert_eq!(parse_number(" ", &RATE), Ok(None));
        assert!(parse_number("", &PORT).is_err());
    }

    #[test]
    fn numbers_are_scaled_for_storage_and_shown_in_the_unit_of_the_field() {
        assert_eq!(parse_number("512", &RATE), Ok(Some(524_288.0)));
        assert_eq!(number_text(Some(524_288.0), &RATE), "512");
        assert_eq!(parse_number("1,25", &SEED_RATIO), Ok(Some(1.25)));
        assert_eq!(number_text(Some(1.25), &SEED_RATIO), "1,25");
        assert_eq!(number_text(Some(50_000.0), &PORT), "50000");
    }

    #[test]
    fn a_limit_is_a_whole_number_of_kilobytes_and_the_smallest_one_stays_editable() {
        assert!(parse_number("0,5", &RATE).is_err());
        assert_eq!(number_text(Some(10_486.0), &RATE), "10");
        assert!(parse_number(&number_text(Some(1024.0), &RATE), &RATE).is_ok());
        assert_eq!(parse_number("0", &RATE), Err("Legalább 1 értékű egész számot adj meg.".into()));
    }

    #[test]
    fn a_port_outside_its_range_names_the_allowed_range() {
        assert_eq!(parse_number("70000", &PORT), Err("1 és 65535 közötti egész számot adj meg.".into()));
        for text in ["12x", "1,5", "-1", "1e3", "."] {
            assert!(parse_number(text, &PORT).is_err(), "{text}");
        }
    }
}
