# PCGen-Rust 产品范围

## 目标

- 多版本 d20 桌面角色规则引擎：原生支持 **D&D 3.0e**、**D&D 3.5e**、**Pathfinder 1e Core（35 技能）**、**Pathfinder 1e Unchained（12 合并技能）** 与**逐级混版（3.P）**，通过无坐标抽象值内核（$\mathcal{U}$）与 8 轴正交 `RuleLens`（$\Pi$）直接投影，不做版本间 AST 互转。
- 严格隔离的可选外部扩展包（`extensions/<pack_id>/`，如 `extensions/pf1_crpg/` 提供 `ext:pf1_crpg:11skill`），核心代码与 `data/` 保持纯桌面官方规则、零 `ext:` 引用。
- 玩家角色 1–20 级。
- 属性、种族、职业、专长、技能、豁免、BAB、AC、HP、多模态武器与握持拓扑、装备、法术（含奥术师混合施法与非 Vancian 五大子系统）、灵能、三层随从与遭遇状态机。
- Gestalt、双进阶职业、可交换变体组合（`SlotTree`）、archetype/substitution、faith/divine lanes。
- 仓内自包含的模块化 RAW TOML 规则库（`data/books/` + `data/lenses/` + `data/profiles/*.toml`，共 127 目录 / 115 书目 / 6 Profile，含纯桌面 `pf1_crb`〔含 8 个 CRB 进阶职业〕、`pf1_advanced`〔15 个 APG/ACG/UM/UC 职业 + Evangelist + 6 个变体，严格隔离 WotC〕与 `pf1_core`/`pf1_unchained`/`pf35_hybrid`，以及 11 个 PF1/混版黄金构筑验证），兼容 PCGen `.pcc/.lst/.pcg` 导入与导出。
- 交互式构筑与遭遇体验：Web（`/build` + `/editor`）与 CLI（`--fcb`、`--archetype` / `level-up --preview`）一致支持分数 FCB 累计与 `SlotTree ⊗` 变体冲突预览；Web 零 JS 遭遇/决策台（`/play-cards` 与 `/decisions` / `/build`）提供交互式 `WieldTopology` 握持模式切换、Martial Flexibility 专长链选择、Shaman 每日灵魂重绑与 Skald `AuraConsent` 同意矩阵。
- CLI + 零 JS Web 工作台（全站统一 `DecisionStatus` 状态徽章）+ 透镜感知 `pcgen-output`（7 种格式，含 Foundry VTT D35E 与 PF1 JSON）+ 外部只读 LuaLaTeX 四页矢量人物卡（`pcgen-tex::build_sheet_extras`，Neo-Arcane / Ink-Saver）。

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
