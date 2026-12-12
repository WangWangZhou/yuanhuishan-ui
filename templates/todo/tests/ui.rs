//! 模板自带冒烟测试：不依赖窗口系统，任何平台都能跑。
//! `scripts/test_quick.py` 会执行它。

use yuanhuishan_core::schema::{parse_yhs, to_yhs, SchemaCompiler};

const UI: &str = include_str!("../ui/main.yhs");

#[test]
fn ui_parses_compiles_and_round_trips() {
    let schema = parse_yhs(UI).expect("ui/main.yhs 必须能解析");
    assert_eq!(schema.version, 1);
    assert!(!schema.content.is_empty(), "界面至少应有一个控件");

    let widgets = SchemaCompiler::compile(&schema).expect("白名单控件必须能编译");
    assert_eq!(widgets.len(), schema.content.len());

    let again = parse_yhs(&to_yhs(&schema)).expect("to_yhs 输出必须能再解析");
    assert_eq!(schema, again, "round-trip 必须语义一致");
}
