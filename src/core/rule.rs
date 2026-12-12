//! 整理规则的数据模型。

/// 规则命中后对文件执行的动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleAction {
    /// 移动到指定目录。
    MoveTo { directory: String },
    /// 按模板重命名。
    Rename { template: String },
    /// 只做标记，不改动文件。
    Mark,
}

/// 一条文件整理规则。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// 规则名称，用于在界面上展示。
    pub name: String,
    /// 文件名匹配式，`*` 匹配任意字符。
    pub pattern: String,
    /// 命中后执行的动作。
    pub action: RuleAction,
}

/// 一组规则，按声明顺序依次匹配。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
}

impl Rule {
    /// 判断文件名是否命中该规则，比较时忽略大小写。
    pub fn matches(&self, file_name: &str) -> bool {
        wildcard_match(&self.pattern, file_name)
    }
}

impl RuleSet {
    /// 返回第一条命中 `file_name` 的规则。
    pub fn first_match(&self, file_name: &str) -> Option<&Rule> {
        self.rules.iter().find(|rule| rule.matches(file_name))
    }
}

/// 简易通配匹配：仅支持 `*` 通配符，其余字符按字面量比较。
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let text = text.to_lowercase();
    let parts: Vec<&str> = pattern.split('*').collect();

    if parts.len() == 1 {
        return pattern == text;
    }

    let mut rest = text.as_str();
    if !rest.starts_with(parts[0]) {
        return false;
    }
    rest = &rest[parts[0].len()..];

    let last = parts.len() - 1;
    for part in parts.iter().take(last) {
        if part.is_empty() {
            continue;
        }
        match rest.find(part) {
            Some(found) => rest = &rest[found + part.len()..],
            None => return false,
        }
    }

    parts[last].is_empty() || rest.ends_with(parts[last])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_pattern_matches_only_same_name() {
        let rule = Rule {
            name: "图片".to_string(),
            pattern: "logo.png".to_string(),
            action: RuleAction::Mark,
        };
        assert!(rule.matches("logo.png"));
        assert!(rule.matches("LOGO.PNG"));
        assert!(!rule.matches("other.png"));
    }

    #[test]
    fn star_pattern_matches_any_suffix() {
        let rule = Rule {
            name: "图片".to_string(),
            pattern: "*.png".to_string(),
            action: RuleAction::Mark,
        };
        assert!(rule.matches("a.png"));
        assert!(rule.matches("deep/nested/a.png"));
        assert!(!rule.matches("a.jpg"));
    }

    #[test]
    fn first_match_returns_earliest_rule() {
        let rules = RuleSet {
            rules: vec![
                Rule {
                    name: "通用".to_string(),
                    pattern: "*".to_string(),
                    action: RuleAction::Mark,
                },
                Rule {
                    name: "图片".to_string(),
                    pattern: "*.png".to_string(),
                    action: RuleAction::Mark,
                },
            ],
        };
        assert_eq!(
            rules.first_match("a.png").map(|rule| rule.name.as_str()),
            Some("通用")
        );
        assert!(rules.first_match("a.png").is_some());
    }
}
