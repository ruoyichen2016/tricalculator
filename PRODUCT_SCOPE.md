# PCGen-Rust 产品范围

## 目标

- D&D 3.0 / 3.5e 个人角色规则引擎。
- Pathfinder 1e **结果级**：正式延后（可复议），见 `ROADMAP.md` P4-DEC-3。
- Pathfinder 1e **作为 3.5e 扩展的变体层（重写，有损）**：已提供 ALPHA 切片；
  只补 PF 的 archetype/职业变体，基础职业复用 3.5e RSRD，
  见 [`docs/PF35E_EXTENSION.md`](docs/PF35E_EXTENSION.md)。
- 玩家角色 1–20 级。
- 属性、种族、职业、专长、技能、豁免、BAB、AC、HP、装备、法术、灵能。
- Gestalt、双进阶职业、archetype/substitution、faith/divine lanes。
- 仓内自包含的模块化 RAW TOML 规则库（`data/books/` + `data/profiles/*.toml`），以及 PCGen `.pcc/.lst/.pcg` 导入与导出。
- CLI + Snapshot JSON + 文本/Markdown/HTML 输出。

## 明确包含

- 灵能：职业、威力、显能者等级、灵能点、威力 DC。
- Gestalt：并行 lane、best HP/BAB/豁免、技能并集、双进阶、slot cost。
- 信仰：deity/domains、多神术 lane、FaithPolicy。
- 迁移期保留 lowered / legacy / unsupported 统计。
- 数据集覆盖：3.0 SRD 与 3.5e RSRD 均在范围内；DS-3E 作回归代理，
  DS-35E 作主验收（见 `docs/TESTING.md` 第 7 节）。
- 职业变体：PF archetype 与 3.5e ACF 是**同一机制**的两种方言
  （`CATEGORY:Archetype` / `CATEGORY:ACF`），引擎都识别，按 ACF 类型标签
  寻址替换（见 `docs/PF35E_EXTENSION.md` 第 5 节）。
  **Unearthed Arcana 等 3.5e 原生 ACF 资料因此可直接使用**
  （实测 UA 产出 28 个变体），但这些资料**尚未纳入验收 cohort**：
  可用 ≠ 已验收。
- KIT / COMPANIONMOD 声明式定义导入与统计（in scope，计入 DS-35E 分母）；
  KIT 运行时随机展开（P4-KIT-2）deferred，见 `docs/archive/P4_DECISIONS.md`。
- 怪物记录（含 monster HD、natural attacks 等）计入范围与覆盖分母。

## 非目标

- 完整 PCGen Java 插件生态。
- 全部历史 tag、第三方资料、所有旧 `.pcg`。
- 旧 Swing/JavaFX GUI。
- 在运行时解析 `.lst`。
- 把派生值写回存档。
- 为了“兼容”而恢复多套并行规则模型。
- XP 表升级计算（G3，P4-DEC-2 结论：dropped；注：3.5e 购点建卡已在 `pcgen-builder::point_buy` 与 `pcgen-cli create --point-buy` 中按个人建卡器需求实装）。
