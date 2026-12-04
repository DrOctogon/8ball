//! Wikimedia daily pageviews of one article (Wikimedia REST API). Days without views are
//! absent from the API response and stay absent.

use crate::{ConnError, Fetched, data_err, encode, fetched, json};

const NAME: &str = "Wikimedia pageviews";

pub(super) fn fetch(
    project: &str,
    article: &str,
    from: &str,
    to: &str,
    agent: &str,
) -> Result<Fetched, ConnError> {
    crate::date_range(NAME, from, to)?;
    let url = format!(
        "https://wikimedia.org/api/rest_v1/metrics/pageviews/per-article/{}/all-access/{}/{}/daily/{}/{}",
        encode(project),
        encode(agent),
        encode(&article.trim().replace(' ', "_")),
        from.replace('-', ""),
        to.replace('-', "")
    );
    parse_pageviews(
        project,
        article,
        agent,
        &crate::get("pageviews", &url, &url)?,
    )
    .map(|f| Fetched { url, ..f })
}

/// Parse a per-article pageviews response (`timestamp` `YYYYMMDD00`).
pub fn parse_pageviews(
    project: &str,
    article: &str,
    agent: &str,
    body: &str,
) -> Result<Fetched, ConnError> {
    let v = json(NAME, body)?;
    let items = v["items"].as_array().ok_or_else(|| {
        data_err(
            NAME,
            v["detail"]
                .as_str()
                .unwrap_or("no items in response")
                .to_string(),
        )
    })?;
    let rows = items
        .iter()
        .map(|i| {
            let t = i["timestamp"].as_str().unwrap_or_default();
            if t.len() < 8 || !t.bytes().all(|b| b.is_ascii_digit()) {
                return Err(data_err(NAME, format!("unexpected timestamp '{t}'")));
            }
            Ok((
                format!("{}-{}-{}", &t[..4], &t[4..6], &t[6..8]),
                i["views"].as_f64(),
            ))
        })
        .collect::<Result<_, ConnError>>()?;
    let mut f = fetched(
        "pageviews",
        "views",
        format!("Daily pageviews of {article} ({project}, {agent})"),
        rows,
    );
    f.units = Some("views".into());
    f.frequency = Some("daily".into());
    Ok(f)
}
