//! Public holiday calendars: Nager.Date (`date.nager.at`, many countries, one request per year)
//! and gov.uk bank holidays (England and Wales, Scotland, Northern Ireland). One row per date
//! with value 1; holiday names go into the description (several on one date are joined).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const NAGER: &str = "https://date.nager.at/api/v3/PublicHolidays/";
const GOVUK: &str = "https://www.gov.uk/bank-holidays.json";
const MAX_YEARS: i32 = 50;

/// Where holidays come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HolidayProvider {
    /// Nager.Date: national (`global`) holidays, plus a region's when `region` is set.
    #[default]
    Nager,
    /// gov.uk bank holidays; `region` is england-and-wales (default), scotland or
    /// northern-ireland.
    Govuk,
}

impl HolidayProvider {
    pub fn catalog_name(self) -> &'static str {
        match self {
            HolidayProvider::Nager => "holidays_nager",
            HolidayProvider::Govuk => "holidays_govuk",
        }
    }
}

impl std::str::FromStr for HolidayProvider {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "nager" => Ok(HolidayProvider::Nager),
            "govuk" => Ok(HolidayProvider::Govuk),
            other => Err(format!(
                "unknown holiday provider '{other}' (nager or govuk)"
            )),
        }
    }
}

pub(super) fn fetch(
    country: &str,
    from_year: i32,
    to_year: i32,
    provider: HolidayProvider,
    region: Option<&str>,
) -> Result<Fetched, ConnError> {
    if from_year > to_year || to_year - from_year >= MAX_YEARS {
        return Err(data_err(
            "holidays",
            format!("years must be ascending and span at most {MAX_YEARS}"),
        ));
    }
    let (holidays, url) = match provider {
        HolidayProvider::Nager => {
            let mut all = Vec::new();
            for year in from_year..=to_year {
                let url = format!("{NAGER}{year}/{}", encode(country));
                all.extend(parse_nager(
                    &crate::get("holidays_nager", &url, &url)?,
                    country,
                    region,
                )?);
            }
            (all, format!("{NAGER}{{year}}/{}", encode(country)))
        }
        HolidayProvider::Govuk => {
            if !matches!(country.to_ascii_uppercase().as_str(), "GB" | "UK") {
                return Err(data_err(
                    "holidays",
                    "the govuk provider covers the United Kingdom only (country GB)",
                ));
            }
            let body = crate::get("holidays_govuk", GOVUK, GOVUK)?;
            (
                parse_govuk(&body, region, from_year, to_year)?,
                GOVUK.to_string(),
            )
        }
    };
    holidays_fetched(provider, country, region, from_year, to_year, holidays)
        .map(|f| Fetched { url, ..f })
}

/// `(date, name)` from one Nager.Date year: national holidays, plus those whose `counties`
/// include `region` (`US-CA` or `CA`) when set.
pub fn parse_nager(
    body: &str,
    country: &str,
    region: Option<&str>,
) -> Result<Vec<(String, String)>, ConnError> {
    let v = json("Nager.Date", body)?;
    let list = v
        .as_array()
        .ok_or_else(|| data_err("Nager.Date", "unexpected response"))?;
    let region = region.map(|r| {
        let r = r.to_ascii_uppercase();
        if r.contains('-') {
            r
        } else {
            format!("{}-{r}", country.to_ascii_uppercase())
        }
    });
    Ok(list
        .iter()
        .filter(|h| {
            h["global"].as_bool() == Some(true)
                || region.as_ref().is_some_and(|r| {
                    h["counties"]
                        .as_array()
                        .is_some_and(|c| c.iter().any(|x| x.as_str() == Some(r.as_str())))
                })
        })
        .map(|h| (str_of(&h["date"]), str_of(&h["name"])))
        .collect())
}

/// `(date, title)` from gov.uk `bank-holidays.json` for one division and year range.
pub fn parse_govuk(
    body: &str,
    region: Option<&str>,
    from_year: i32,
    to_year: i32,
) -> Result<Vec<(String, String)>, ConnError> {
    let v = json("gov.uk", body)?;
    let division = region.unwrap_or("england-and-wales");
    let events = v[division]["events"].as_array().ok_or_else(|| {
        data_err(
            "gov.uk",
            format!("no division '{division}' (england-and-wales, scotland or northern-ireland)"),
        )
    })?;
    Ok(events
        .iter()
        .map(|e| (str_of(&e["date"]), str_of(&e["title"])))
        .filter(|(d, _)| {
            d.get(..4)
                .and_then(|y| y.parse::<i32>().ok())
                .is_some_and(|y| (from_year..=to_year).contains(&y))
        })
        .collect())
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// One row per date (value 1); names, joined per date, go into the description.
pub fn holidays_fetched(
    provider: HolidayProvider,
    country: &str,
    region: Option<&str>,
    from_year: i32,
    to_year: i32,
    mut holidays: Vec<(String, String)>,
) -> Result<Fetched, ConnError> {
    holidays.retain(|(d, _)| !d.is_empty());
    if holidays.is_empty() {
        return Err(data_err(
            "holidays",
            format!("no holidays for {country} {from_year}–{to_year}"),
        ));
    }
    holidays.sort();
    holidays.dedup();
    let mut named: Vec<(String, String)> = Vec::new();
    for (d, n) in holidays {
        match named.last_mut() {
            Some((last, names)) if *last == d => {
                names.push_str(" / ");
                names.push_str(&n);
            }
            _ => named.push((d, n)),
        }
    }
    let source = match provider {
        HolidayProvider::Nager => "Nager.Date",
        HolidayProvider::Govuk => "gov.uk",
    };
    let place = match region {
        Some(r) => format!("{} {r}", country.to_ascii_uppercase()),
        None => country.to_ascii_uppercase(),
    };
    let list: Vec<String> = named.iter().map(|(d, n)| format!("{d} {n}")).collect();
    let description = format!(
        "Public holidays, {place}, {from_year}–{to_year} ({source}): {}",
        list.join("; ")
    );
    let mut f = fetched(
        "holidays",
        "holiday",
        description,
        named.into_iter().map(|(d, _)| (d, Some(1.0))).collect(),
    );
    f.frequency = Some("daily (holiday dates)".into());
    Ok(f)
}
