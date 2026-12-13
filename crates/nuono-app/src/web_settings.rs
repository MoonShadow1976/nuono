//! 宿主内置联网搜索与网页抓取工具的配置结构及校验规则。
use nuono_error::{NuonoError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebProvider {
    Tavily,
    Exa,
    Firecrawl,
    Jina,
    Deepseek,
    Anysearch,
    Bocha,
    Brave,
    Serper,
    Searxng,
    Duckduckgo,
    Local,
    Browser,
}

impl WebProvider {
    pub const ALL: [Self; 13] = [
        Self::Tavily,
        Self::Exa,
        Self::Firecrawl,
        Self::Jina,
        Self::Deepseek,
        Self::Anysearch,
        Self::Bocha,
        Self::Brave,
        Self::Serper,
        Self::Searxng,
        Self::Duckduckgo,
        Self::Local,
        Self::Browser,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Tavily => "tavily",
            Self::Exa => "exa",
            Self::Firecrawl => "firecrawl",
            Self::Jina => "jina",
            Self::Deepseek => "deepseek",
            Self::Anysearch => "anysearch",
            Self::Bocha => "bocha",
            Self::Brave => "brave",
            Self::Serper => "serper",
            Self::Searxng => "searxng",
            Self::Duckduckgo => "duckduckgo",
            Self::Local => "local",
            Self::Browser => "browser",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Tavily => "Tavily",
            Self::Exa => "Exa",
            Self::Firecrawl => "Firecrawl",
            Self::Jina => "Jina",
            Self::Deepseek => "DeepSeek",
            Self::Anysearch => "AnySearch",
            Self::Bocha => "博查 Bocha",
            Self::Brave => "Brave Search",
            Self::Serper => "Serper",
            Self::Searxng => "SearXNG",
            Self::Duckduckgo => "DuckDuckGo",
            Self::Local => "本机直连",
            Self::Browser => "本机浏览器",
        }
    }

    pub fn supports_search(self) -> bool {
        matches!(
            self,
            Self::Tavily
                | Self::Exa
                | Self::Firecrawl
                | Self::Jina
                | Self::Deepseek
                | Self::Anysearch
                | Self::Bocha
                | Self::Brave
                | Self::Serper
                | Self::Searxng
                | Self::Duckduckgo
        )
    }

    pub fn supports_fetch(self) -> bool {
        matches!(
            self,
            Self::Tavily
                | Self::Exa
                | Self::Firecrawl
                | Self::Jina
                | Self::Deepseek
                | Self::Anysearch
                | Self::Local
                | Self::Browser
        )
    }

    /// 是否强制要求配置 API Key 才能启用（AnySearch 支持匿名额度，密钥可选）。
    pub fn requires_api_key(self) -> bool {
        matches!(
            self,
            Self::Tavily
                | Self::Exa
                | Self::Firecrawl
                | Self::Jina
                | Self::Deepseek
                | Self::Bocha
                | Self::Brave
                | Self::Serper
        )
    }

    /// 是否接受用户保存 API Key（含必填与可选两种情况）。
    pub fn supports_api_key(self) -> bool {
        self.secret_key().is_some()
    }

    pub fn secret_key(self) -> Option<&'static str> {
        match self {
            Self::Tavily => Some("ai.web.tavily_api_key"),
            Self::Exa => Some("ai.web.exa_api_key"),
            Self::Firecrawl => Some("ai.web.firecrawl_api_key"),
            Self::Jina => Some("ai.web.jina_api_key"),
            Self::Deepseek => Some("ai.web.deepseek_api_key"),
            Self::Anysearch => Some("ai.web.anysearch_api_key"),
            Self::Bocha => Some("ai.web.bocha_api_key"),
            Self::Brave => Some("ai.web.brave_api_key"),
            Self::Serper => Some("ai.web.serper_api_key"),
            Self::Searxng | Self::Duckduckgo | Self::Local | Self::Browser => None,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebStrategy {
    #[default]
    PrimaryOnly,
    Fallback,
    RoundRobin,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchDepth {
    #[default]
    Basic,
    Advanced,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebCredentials {
    pub tavily_api_key: Option<String>,
    pub exa_api_key: Option<String>,
    pub firecrawl_api_key: Option<String>,
    pub jina_api_key: Option<String>,
    pub deepseek_api_key: Option<String>,
    pub anysearch_api_key: Option<String>,
    pub bocha_api_key: Option<String>,
    pub brave_api_key: Option<String>,
    pub serper_api_key: Option<String>,
}

impl std::fmt::Debug for WebCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map()
            .entries(
                WebProvider::ALL
                    .into_iter()
                    .filter(|p| p.supports_api_key())
                    .map(|p| (p.id(), self.key(p).is_some())),
            )
            .finish()
    }
}

impl WebCredentials {
    pub fn field_mut(&mut self, provider: WebProvider) -> Option<&mut Option<String>> {
        match provider {
            WebProvider::Tavily => Some(&mut self.tavily_api_key),
            WebProvider::Exa => Some(&mut self.exa_api_key),
            WebProvider::Firecrawl => Some(&mut self.firecrawl_api_key),
            WebProvider::Jina => Some(&mut self.jina_api_key),
            WebProvider::Deepseek => Some(&mut self.deepseek_api_key),
            WebProvider::Anysearch => Some(&mut self.anysearch_api_key),
            WebProvider::Bocha => Some(&mut self.bocha_api_key),
            WebProvider::Brave => Some(&mut self.brave_api_key),
            WebProvider::Serper => Some(&mut self.serper_api_key),
            WebProvider::Searxng
            | WebProvider::Duckduckgo
            | WebProvider::Local
            | WebProvider::Browser => None,
        }
    }

    pub fn key(&self, provider: WebProvider) -> Option<&str> {
        let value = match provider {
            WebProvider::Tavily => &self.tavily_api_key,
            WebProvider::Exa => &self.exa_api_key,
            WebProvider::Firecrawl => &self.firecrawl_api_key,
            WebProvider::Jina => &self.jina_api_key,
            WebProvider::Deepseek => &self.deepseek_api_key,
            WebProvider::Anysearch => &self.anysearch_api_key,
            WebProvider::Bocha => &self.bocha_api_key,
            WebProvider::Brave => &self.brave_api_key,
            WebProvider::Serper => &self.serper_api_key,
            WebProvider::Searxng
            | WebProvider::Duckduckgo
            | WebProvider::Local
            | WebProvider::Browser => return None,
        };
        value.as_deref().filter(|s| !s.trim().is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebSearchSettings {
    pub enabled: bool,
    pub primary: WebProvider,
    pub strategy: WebStrategy,
    pub fallbacks: Vec<WebProvider>,
    pub timeout_secs: u64,
    pub max_results: usize,
    pub search_depth: SearchDepth,
    /// 自建 SearXNG 实例根地址（例如 `https://search.example.com` 或 `http://127.0.0.1:8080`）。
    pub searxng_url: String,
}

impl Default for WebSearchSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            primary: WebProvider::Tavily,
            strategy: WebStrategy::PrimaryOnly,
            fallbacks: vec![],
            timeout_secs: 15,
            max_results: 5,
            search_depth: SearchDepth::Basic,
            searxng_url: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebFetchSettings {
    pub enabled: bool,
    pub primary: WebProvider,
    pub strategy: WebStrategy,
    pub fallbacks: Vec<WebProvider>,
    pub timeout_secs: u64,
    pub max_content_chars: usize,
}

impl Default for WebFetchSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            primary: WebProvider::Jina,
            strategy: WebStrategy::PrimaryOnly,
            fallbacks: vec![],
            timeout_secs: 15,
            max_content_chars: 12_000,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebProxyMode {
    /// 跟随宿主系统代理与环境变量（HTTP_PROXY / HTTPS_PROXY）。
    #[default]
    System,
    /// 不走任何代理，直连目标地址。
    Direct,
    /// 使用下方手动填写的 HTTP/HTTPS 代理地址。
    Custom,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebProxySettings {
    pub mode: WebProxyMode,
    pub url: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebSettings {
    pub search: WebSearchSettings,
    pub fetch: WebFetchSettings,
    pub proxy: WebProxySettings,
    /// 联网回复时是否要求模型自动附带参考来源链接（默认关闭，仅在用户主动追问时给出）。
    pub cite_sources: bool,
    pub credentials: WebCredentials,
}

pub fn validate_proxy_url(raw: &str) -> Result<()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return invalid("请填写有效的代理地址（如 http://127.0.0.1:7890）".into());
    }
    let url = url::Url::parse(trimmed)
        .map_err(|_| NuonoError::ConfigValidation("代理地址格式无效".into()))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || url.fragment().is_some()
    {
        return invalid("代理地址仅支持 HTTP/HTTPS 协议（如 http://127.0.0.1:7890）".into());
    }
    Ok(())
}

pub fn validate_searxng_url(raw: &str) -> Result<()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return invalid("请填写有效的 SearXNG 实例地址".into());
    }
    let url = url::Url::parse(trimmed)
        .map_err(|_| NuonoError::ConfigValidation("SearXNG 实例地址格式无效".into()))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return invalid("SearXNG 实例地址必须是有效的 HTTP/HTTPS 地址且不能包含账号密码".into());
    }
    Ok(())
}

impl WebSettings {
    pub fn validate(&self) -> Result<()> {
        for (label, is_fetch, enabled, primary, strategy, fallbacks, timeout, max_fallbacks) in [
            (
                "联网搜索",
                false,
                self.search.enabled,
                self.search.primary,
                self.search.strategy,
                &self.search.fallbacks,
                self.search.timeout_secs,
                10usize,
            ),
            (
                "网页读取",
                true,
                self.fetch.enabled,
                self.fetch.primary,
                self.fetch.strategy,
                &self.fetch.fallbacks,
                self.fetch.timeout_secs,
                7usize,
            ),
        ] {
            if !(1..=60).contains(&timeout) {
                return invalid(format!("{label}超时须为 1–60 秒"));
            }
            if fallbacks.len() > max_fallbacks {
                return invalid(format!("{label}最多配置 {max_fallbacks} 个备用源"));
            }
            let supported = |provider: WebProvider| {
                if is_fetch {
                    provider.supports_fetch()
                } else {
                    provider.supports_search()
                }
            };
            if !supported(primary) {
                return invalid(format!("{}不支持{label}", primary.name()));
            }
            let mut seen = vec![primary];
            for fallback in fallbacks {
                if !supported(*fallback) {
                    return invalid(format!("{}不支持{label}", fallback.name()));
                }
                if seen.contains(fallback) {
                    return invalid(format!("{label}的主用和备用源不能重复"));
                }
                seen.push(*fallback);
            }
            if enabled {
                for source in selected_sources(primary, strategy, fallbacks) {
                    if source.requires_api_key() && self.credentials.key(source).is_none() {
                        return invalid(format!("{label}启用前请配置 {} API 密钥", source.name()));
                    }
                    if source == WebProvider::Searxng {
                        validate_searxng_url(&self.search.searxng_url)?;
                    }
                }
            }
        }
        if !self.search.searxng_url.trim().is_empty() {
            validate_searxng_url(&self.search.searxng_url)?;
        }
        if self.proxy.mode == WebProxyMode::Custom || !self.proxy.url.trim().is_empty() {
            validate_proxy_url(&self.proxy.url)?;
        }
        if !(1..=20).contains(&self.search.max_results) {
            return invalid("搜索结果数须为 1–20".into());
        }
        if !(1000..=50_000).contains(&self.fetch.max_content_chars) {
            return invalid("网页正文上限须为 1000–50000 字符".into());
        }
        for provider in WebProvider::ALL {
            if let Some(key) = self.credentials.key(provider)
                && (key.len() > 4096 || key.chars().any(char::is_control))
            {
                return invalid(format!("{} API 密钥格式无效", provider.name()));
            }
        }
        Ok(())
    }

    pub fn allows_tool(&self, name: &str) -> bool {
        match name {
            "web.search" => self.search.enabled,
            "web.fetch" => self.fetch.enabled,
            _ => true,
        }
    }
}

pub fn selected_sources(
    primary: WebProvider,
    strategy: WebStrategy,
    fallbacks: &[WebProvider],
) -> Vec<WebProvider> {
    let mut sources = vec![primary];
    if strategy != WebStrategy::PrimaryOnly {
        sources.extend_from_slice(fallbacks);
    }
    sources
}

fn invalid<T>(message: String) -> Result<T> {
    Err(NuonoError::ConfigValidation(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_disabled_and_require_credentials_only_for_active_sources() {
        let mut cfg = WebSettings::default();
        cfg.validate().unwrap();
        assert!(!cfg.allows_tool("web.search"));
        assert!(!cfg.allows_tool("web.fetch"));
        assert!(cfg.allows_tool("memory.read"));
        cfg.search.enabled = true;
        assert!(cfg.validate().is_err());
        cfg.credentials.tavily_api_key = Some("fixture".into());
        cfg.search.fallbacks.push(WebProvider::Exa);
        cfg.validate().unwrap();
        cfg.search.strategy = WebStrategy::Fallback;
        assert!(cfg.validate().is_err());
        cfg.credentials.exa_api_key = Some("fixture".into());
        cfg.validate().unwrap();
        cfg.search.fallbacks.push(WebProvider::Tavily);
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn keyless_and_self_hosted_sources_validate_capabilities_and_urls() {
        let mut cfg = WebSettings::default();
        cfg.search.enabled = true;
        cfg.search.primary = WebProvider::Duckduckgo;
        cfg.fetch.enabled = true;
        cfg.fetch.primary = WebProvider::Local;
        cfg.fetch.strategy = WebStrategy::Fallback;
        cfg.fetch.fallbacks = vec![WebProvider::Browser];
        cfg.validate().unwrap();

        // SearXNG 启用时必须填写实例地址
        cfg.search.primary = WebProvider::Searxng;
        assert!(cfg.validate().is_err());
        cfg.search.searxng_url = "http://127.0.0.1:8080".into();
        cfg.validate().unwrap();

        // 抓取专用源不能配进搜索
        cfg.search.primary = WebProvider::Browser;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn legacy_defaults_unknown_fields_and_secret_debug_are_safe() {
        let mut cfg: WebSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg, WebSettings::default());
        assert!(serde_json::from_str::<WebSettings>(r#"{"unknown":true}"#).is_err());
        cfg.credentials.jina_api_key = Some("never-show-this-key".into());
        assert!(!format!("{cfg:?}").contains("never-show-this-key"));
    }
}
