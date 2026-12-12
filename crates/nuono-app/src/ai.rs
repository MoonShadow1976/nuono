//! 应用层模型路由匹配与基础模型接口重导出。
pub use nuono_ai::*;

/// 判断模型是否匹配路由引用（同时支持 `id:<编号>` 精确引用与忽略大小写的名称、模型名或提供方别名）。
pub fn model_route_matches(
    id: i64,
    name: &str,
    model: &str,
    provider: &str,
    reference: &str,
) -> bool {
    let reference = reference.trim();
    if let Some(id_ref) = reference.strip_prefix("id:") {
        return id_ref.parse::<i64>().ok() == Some(id);
    }
    name.eq_ignore_ascii_case(reference)
        || model.eq_ignore_ascii_case(reference)
        || provider.eq_ignore_ascii_case(reference)
}

#[cfg(test)]
mod route_tests {
    use super::model_route_matches;

    #[test]
    fn stable_identity_survives_rename_without_alias_collisions() {
        assert!(model_route_matches(
            12, "renamed", "model", "vendor", "id:12"
        ));
        assert!(!model_route_matches(13, "id:12", "id:12", "id:12", "id:12"));
        assert!(!model_route_matches(12, "x", "x", "x", "id:bad"));
        assert!(model_route_matches(
            12,
            "Primary",
            "model",
            "vendor",
            " primary "
        ));
    }
}
