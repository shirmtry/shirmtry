//! Update just the generated section of the GitHub profile.
#[cfg(not(target_arch = "wasm32"))]
mod native {
    use chrono::Utc;
    use reqwest::blocking::Client;
    use serde::Deserialize;
    use std::{env, error::Error, fs, time::Duration};
    const START: &str = "<!-- AUTO:START -->";
    const END: &str = "<!-- AUTO:END -->";
    #[derive(Deserialize)]
    struct User {
        public_repos: Option<usize>,
    }
    #[derive(Deserialize, Default)]
    struct Repo {
        #[serde(default)]
        fork: bool,
        #[serde(default)]
        stargazers_count: u64,
        language: Option<String>,
    }
    fn summarize(repos: &[Repo]) -> (usize, u64, String) {
        // Stable sorting retains first appearance when language counts are tied.
        let mut counts: Vec<(&str, usize)> = vec![];
        let (mut owned, mut stars) = (0, 0);
        for repo in repos.iter().filter(|r| !r.fork) {
            owned += 1;
            stars += repo.stargazers_count;
            if let Some(lang) = repo.language.as_deref().filter(|s| !s.is_empty()) {
                if let Some((_, i)) = counts.iter_mut().find(|(name, _)| *name == lang) {
                    *i += 1
                } else {
                    counts.push((lang, 1))
                }
            }
        }
        counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        let langs = counts
            .into_iter()
            .take(3)
            .map(|(lang, _)| lang)
            .collect::<Vec<_>>()
            .join(", ");
        (
            owned,
            stars,
            if langs.is_empty() {
                "n/a".into()
            } else {
                langs
            },
        )
    }
    fn render(
        text: &str,
        stamp: &str,
        total: usize,
        stars: u64,
        langs: &str,
    ) -> Result<String, &'static str> {
        if text.matches(START).count() != 1 || text.matches(END).count() != 1 {
            return Err("expected exactly one AUTO block");
        }
        let (prefix, rest) = text.split_once(START).ok_or("missing start marker")?;
        let (_, suffix) = rest
            .split_once(END)
            .ok_or("end marker must follow start marker")?;
        Ok(format!("{prefix}{START}\n<sub>Last auto-update: <b>{stamp}</b> · <b>{total}</b> public repos · <b>{stars}</b> stars · top language <b>{langs}</b> · <a href=\".github/workflows/update-profile.yml\">telemetry workflow</a></sub>\n{END}{suffix}"))
    }
    pub fn run() -> Result<(), Box<dyn Error>> {
        let login = env::var("GH_LOGIN").unwrap_or_else(|_| "shirmtry".into());
        if login.is_empty()
            || !login
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err("invalid GitHub login".into());
        }
        let token = env::var("GH_TOKEN").unwrap_or_default();
        let client = Client::builder()
            .user_agent(format!("{login}-profile-telemetry"))
            .timeout(Duration::from_secs(30))
            .build()?;
        let get = |suffix: &str| {
            let req = client
                .get(format!("https://api.github.com/users/{login}{suffix}"))
                .header("Accept", "application/vnd.github+json");
            let req = if token.is_empty() {
                req
            } else {
                req.bearer_auth(&token)
            };
            req.send()?.error_for_status()
        };
        let user = get("")?.json::<User>()?;
        let mut repos = Vec::new();
        for page in 1.. {
            let batch =
                get(&format!("/repos?per_page=100&type=owner&page={page}"))?.json::<Vec<Repo>>()?;
            let last = batch.len() < 100;
            repos.extend(batch);
            if last {
                break;
            }
        }
        let (count, stars, langs) = summarize(&repos);
        let stamp = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let text = fs::read_to_string("README.md")?;
        let updated = render(
            &text,
            &stamp,
            user.public_repos.unwrap_or(count),
            stars,
            &langs,
        )?;
        if text == updated {
            println!("no change")
        } else {
            fs::write("README.md", updated)?;
            println!("updated: {stamp}, {count} repos, {stars} stars, {langs}");
        }
        Ok(())
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn empty_and_forks() {
            let data = [
                Repo {
                    fork: true,
                    stargazers_count: 90,
                    language: Some("Go".into()),
                },
                Repo::default(),
            ];
            assert_eq!(summarize(&data), (1, 0, "n/a".into()));
        }
        #[test]
        fn ties_and_more_than_one_page() {
            let mut data = Vec::new();
            for l in ["Go", "Rust", "C", "JS"]
                .into_iter()
                .chain(std::iter::repeat_n("Rust", 98))
            {
                data.push(Repo {
                    language: Some(l.into()),
                    stargazers_count: 1,
                    ..Default::default()
                })
            }
            assert_eq!(summarize(&data), (102, 102, "Rust, Go, C".into()));
        }
        #[test]
        fn malformed_blocks_rejected() {
            for input in [
                String::new(),
                format!("{END}{START}"),
                format!("{START}{END}{START}{END}"),
                START.to_owned(),
            ] {
                assert!(render(&input, "", 0, 0, "").is_err())
            }
        }
        #[test]
        fn only_the_block_changes() {
            let original = format!("intro tiếng Việt\r\n{START}\nold\n{END}\ntail");
            let rewrite = |s: &str| render(s, "2026-12-31 01:00 UTC", 120, 42, "Rust, Go").unwrap();
            let first = rewrite(&original);
            assert_eq!(first, rewrite(&first));
            assert!(first.starts_with("intro tiếng Việt\r\n"));
            assert!(first.ends_with("\ntail"));
            assert!(first.contains("<b>120</b> public repos · <b>42</b> stars"));
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    native::run()
}
#[cfg(target_arch = "wasm32")]
fn main() {}
