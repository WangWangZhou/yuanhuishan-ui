## [1.2.0] - 多后端对齐版

- 铁律补：core 零依赖、工厂只在 yuanhuishan-runtime、预乘拆分 + 彩色断言
- references/backend-rules.md 新增多后端扩展（三步 + 四道闸）；architecture.md 工厂改 BackendRegistry
- assets/backend-method.rs 去掉 to_skia_premul，改 to_paint_color
- description 扩到多后端触发

## [1.1.0] - 优化自循环

- 新增 references/optimization.md：反馈闭环、五部件归因、五个优化杠杆、版本化、迭代节奏
- 新增 scripts/replay_golden_tasks.py：黄金任务集回放脚手架（防优化退化）
- SKILL.md 新增「如何维护与优化本 Skill」一节
- 版本升至 1.1.0

