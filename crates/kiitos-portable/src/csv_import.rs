//! CSV import: `name,address,port,username,group,tags`.
//! Nested groups use `/`; tags are separated by `;`.

use serde::Serialize;
use ts_rs::TS;

use crate::Result;

pub const TEMPLATE: &str = "name,address,port,username,group,tags\nweb-01,10.0.1.10,22,operador,Producción/Web,web;nginx\n";

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize, TS)]
#[ts(export)]
pub struct CsvHost {
    pub name: String,
    pub address: String,
    pub port: Option<i64>,
    pub username: Option<String>,
    pub group_path: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct CsvParse {
    pub hosts: Vec<CsvHost>,
    pub errors: Vec<String>,
}

pub fn parse(text: &str) -> Result<CsvParse> {
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = rdr
        .headers()?
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let col = |name: &str| headers.iter().position(|h| h == name);
    let (ci_name, ci_addr) = (col("name"), col("address"));
    let mut out = CsvParse::default();
    for (i, rec) in rdr.records().enumerate() {
        let line = i + 2;
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                out.errors
                    .push(kiitos_i18n::t!("csv.line", line = line, error = e));
                continue;
            }
        };
        let get = |c: Option<usize>| {
            c.and_then(|c| rec.get(c))
                .map(str::to_string)
                .filter(|s| !s.is_empty())
        };
        let (Some(name), Some(address)) = (get(ci_name), get(ci_addr)) else {
            out.errors.push(kiitos_i18n::t!("csv.missing", line = line));
            continue;
        };
        let port = match get(col("port")) {
            Some(p) => match p.parse::<i64>() {
                Ok(v) if (1..=65535).contains(&v) => Some(v),
                _ => {
                    out.errors
                        .push(kiitos_i18n::t!("csv.port", line = line, port = p));
                    continue;
                }
            },
            None => None,
        };
        out.hosts.push(CsvHost {
            name,
            address,
            port,
            username: get(col("username")),
            group_path: get(col("group"))
                .map(|g| {
                    g.split('/')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            tags: get(col("tags"))
                .map(|t| {
                    t.split(';')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_template_and_reports_errors() {
        let text = format!("{TEMPLATE}bad,,22,,,\nx,1.2.3.4,99999,,,\ny,1.2.3.5,,,,\n");
        let r = parse(&text).unwrap();
        assert_eq!(r.hosts.len(), 2);
        assert_eq!(
            r.hosts[0].group_path,
            vec!["Producción".to_string(), "Web".to_string()]
        );
        assert_eq!(
            r.hosts[0].tags,
            vec!["web".to_string(), "nginx".to_string()]
        );
        assert_eq!(r.hosts[1].port, None);
        assert_eq!(r.errors.len(), 2);
    }
}
