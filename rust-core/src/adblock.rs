//! adblock: domain/path blocklist used to strip telemetry and sponsored promotions.
//!
//! Matching is suffix-based on registrable host names: a rule `graph.facebook.com` blocks that
//! exact host and any subdomain, while a rule `facebook.com` blocks the whole domain tree. An
//! optional path prefix narrows a rule to specific URLs. The whole matcher is a small reversed
//! label trie so lookups are O(labels) regardless of rule count.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Node {
    children: HashMap<String, usize>,
    /// Rule terminates here → block when no path restriction.
    terminal: bool,
    /// Path prefixes that must match for a terminal-unrestricted rule (empty = any path).
    paths: Vec<String>,
}

impl Node {
    fn new() -> Self {
        Node { children: HashMap::new(), terminal: false, paths: Vec::new() }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Blocklist {
    nodes: Vec<Node>,
}

impl Blocklist {
    pub fn new() -> Self {
        Blocklist { nodes: vec![Node::new()] }
    }

    /// Build from plain-text rules (one per line, `#` comments, optional `/path` suffix).
    pub fn from_rules(text: &str) -> Self {
        let mut b = Self::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
                continue;
            }
            if let Some((host, path)) = line.split_once('/') {
                b.add(host, Some(path));
            } else {
                b.add(line, None);
            }
        }
        b
    }

    /// Insert a rule. `host` may be a bare domain; `path` optionally restricts matching.
    pub fn add(&mut self, host: &str, path: Option<&str>) {
        let host = normalize_host(host);
        if host.is_empty() {
            return;
        }
        let mut cur = 0usize;
        for label in host.rsplit('.') {
            let next = match self.nodes[cur].children.get(label) {
                Some(&n) => n,
                None => {
                    let idx = self.nodes.len();
                    self.nodes.push(Node::new());
                    self.nodes[cur].children.insert(label.to_string(), idx);
                    idx
                }
            };
            cur = next;
        }
        self.nodes[cur].terminal = true;
        if let Some(p) = path {
            let p = p.trim_start_matches('/');
            if !p.is_empty() {
                self.nodes[cur].paths.push(p.to_string());
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.len() == 1
    }

    /// True if `host` (optionally with `path`) matches any rule.
    pub fn is_blocked(&self, host: &str, path: &str) -> bool {
        let host = normalize_host(host);
        if host.is_empty() {
            return false;
        }
        let path = path.trim_start_matches('/');
        let mut cur = 0usize;
        for label in host.rsplit('.') {
            match self.nodes[cur].children.get(label) {
                Some(&n) => cur = n,
                None => return false,
            }
            let node = &self.nodes[cur];
            if node.terminal {
                if node.paths.is_empty() {
                    return true;
                }
                if node.paths.iter().any(|p| starts_with_path(path, p)) {
                    return true;
                }
            }
        }
        false
    }
}

fn normalize_host(host: &str) -> String {
    let mut h = host.trim().to_ascii_lowercase();
    if let Some(stripped) = h.strip_prefix("www.") {
        h = stripped.to_string();
    }
    if h.ends_with('.') {
        h.pop();
    }
    h
}

fn starts_with_path(path: &str, prefix: &str) -> bool {
    // Match at a path-segment boundary so `api` does not match `apix`.
    if !path.starts_with(prefix) {
        return false;
    }
    match path.as_bytes().get(prefix.len()) {
        None | Some(b'/') | Some(b'?') | Some(b'&') => true,
        _ => prefix.ends_with('/'),
    }
}

/// Built-in telemetry/crash-reporting hosts stripped when the user opts in to "no telemetry".
pub const DEFAULT_RULES: &str = "\
# Google / Firebase analytics & crashlytics
app-measurement.com
firebase-settings.crashlytics.com
firebaseinstallations.googleapis.com
# Facebook / Meta SDK telemetry
graph.facebook.com
graph.instagram.com
# Adjust / AppsFlyer / Kochava attribution
app.adjust.com
app.appsflyer.com
api2.appsflyer.com
# Branch / Amplitude / Mixpanel product analytics
api2.branch.io
api.amplitude.com
api.mixpanel.com
";

use once_cell::sync::Lazy;

static DEFAULT_LIST: Lazy<Blocklist> = Lazy::new(|| Blocklist::from_rules(DEFAULT_RULES));

/// The shared built-in blocklist.
pub fn default_list() -> &'static Blocklist {
    &DEFAULT_LIST
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Blocklist {
        Blocklist::from_rules(
            "# telemetry\n\
             graph.facebook.com\n\
             app-measurement.com\n\
             t.me/addstickers\n\
             ! banner comments ignored\n\
             firebase-settings.crashlytics.com\n",
        )
    }

    #[test]
    fn exact_and_subdomain() {
        let b = list();
        assert!(b.is_blocked("graph.facebook.com", "/"));
        assert!(b.is_blocked("abc.graph.facebook.com", "/"));
        assert!(!b.is_blocked("facebook.com", "/"));
        assert!(!b.is_blocked("graphx.facebook.com", "/"));
    }

    #[test]
    fn parent_domain_rule_blocks_tree() {
        let mut b = Blocklist::new();
        b.add("facebook.com", None);
        assert!(b.is_blocked("graph.facebook.com", "/"));
        assert!(b.is_blocked("facebook.com", "/"));
        assert!(!b.is_blocked("notfacebook.com", "/"));
    }

    #[test]
    fn path_restriction() {
        let b = list();
        assert!(b.is_blocked("t.me", "/addstickers/abc"));
        assert!(!b.is_blocked("t.me", "/s/joinchannel"));
        // Segment boundary: /addstickersX must not match /addstickers.
        assert!(!b.is_blocked("t.me", "/addstickersX"));
    }

    #[test]
    fn case_and_www_insensitive() {
        let b = list();
        assert!(b.is_blocked("GRAPH.FaceBook.com", "/"));
        assert!(b.is_blocked("www.graph.facebook.com", "/"));
    }

    #[test]
    fn empty_list_blocks_nothing() {
        let b = Blocklist::from_rules("# nothing\n\n");
        assert!(b.is_empty());
        assert!(!b.is_blocked("graph.facebook.com", "/"));
    }

    #[test]
    fn trailing_dot_host() {
        let b = list();
        assert!(b.is_blocked("app-measurement.com.", "/v1"));
    }

    #[test]
    fn default_list_blocks_telemetry() {
        assert!(default_list().is_blocked("app-measurement.com", "/"));
        assert!(default_list().is_blocked("graph.facebook.com", "/tr"));
        assert!(default_list().is_blocked("api2.branch.io", "/v1"));
        assert!(!default_list().is_blocked("telegram.org", "/"));
        assert!(!default_list().is_blocked("t.me", "/proxy"));
        assert!(!default_list().is_blocked("example.com", "/"));
    }
}
