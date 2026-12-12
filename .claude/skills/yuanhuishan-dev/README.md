# yuanhuishan-dev Skill

把 yuanhuishan-UI 已定的架构与纪律固化成 AI 可执行的技能：
让 AI 在划定边界内**填空 + 校验**，不做架构决策。

## 目录

```
yuanhuishan-dev/
├── SKILL.md                    # 入口：frontmatter 触发条件 + 铁律 + 工作流
├── references/                 # 按需加载的知识（用到才读，省上下文）
│   ├── architecture.md         分层 / 三 trait / CanvasBackend 契约
│   ├── backend-rules.md        双后端治理 + trait 边界红线 + 何时不做双后端
│   ├── yhs-spec.md             .yhs 语法规格
│   ├── coding-conventions.md   命名 / 错误 / SIMD 等红线
│   └── testing.md              测试金字塔 + 双跑黄金图纪律
├── assets/                     # 套用模板
│   ├── widget-template.rs      新控件骨架
│   ├── backend-method.rs       新绘制方法双后端模板
│   ├── component.yhs           .yhs 组件示例
│   └── golden-scene.rs         黄金图场景模板
├── scripts/                    # 确定性干活脚本（AI 调，不自己写）
│   ├── check_boundary.py       core 零引擎类型检查
│   ├── new_widget.py           一键生成 Widget+.yhs+单测三件套
│   ├── dual_golden.py          双后端黄金图比对
│   ├── verify.sh               build+clippy+test+boundary 一条龙
│   └── skill_selfcheck.py      Skill 自身完整性自检
└── examples/                   # few-shot 范例
    ├── button-complete.rs      完整正确的 Button
    └── selection-rect.yhs      完整正确的 .yhs
```

## 安装

把整个 `yuanhuishan-dev/` 目录放进项目的技能目录：

- Claude Code：`.claude/skills/yuanhuishan-dev/`
- 其它 Agent：按各自的 skills 约定放置（通常 `.skills/` 或 `skill/`）

放好后，当你在项目里说"新增一个控件 / 补双后端方法 / 写 .yhs / 跑双后端校验"时，
Agent 会自动加载本技能并按铁律执行。

## 快速验证

```bash
python scripts/skill_selfcheck.py     # 结构 + frontmatter 自检
python scripts/check_boundary.py <项目根>   # 在 yuanhuishan workspace 里查边界
```

## 设计原则

1. **脚本化优于现场写**：有确定答案的活（build / grep 边界 / 图像比对）封成脚本，AI 只调不写。
2. **知识按需加载**：SKILL.md 保持短（总纲+铁律），细节拆到 references/。
3. **few-shot 范例**：examples/ 放完整正确的样板，AI 照抄比看规格更快做对。
4. **安全阀**：涉及引依赖 / 改 trait / 跨平台策略，AI 必须反问，不擅自决定。
