# 测试与门禁

> 本文描述**当前实际存在**的测试分层与命令（2026-12 对齐）。早期的
> `coverage_gate.py` / `fetch_testdata.sh` / `check_testdata.sh` /
> `broad_oracle.py` / `snapshot_diff_archive.py` / `testdata.lock.json`
> 已在提交 `f5682c1` 中删除；`tests/fixtures/coverage/` 与
> `tests/fixtures/differential/` 下的 baseline JSON 只是历史产物，目前没有
> 脚本读取它们。

## 1. 测试分层

| 层 | 命令 | 需要 `../raw/pcgen-master` | 何时运行 |
|---|---|---|---|
| 定向（日常） | `cargo test -p <crate> [--test <name>] [过滤词]` | 视用例 | 每次修改后，按影响范围选择 |
| no-data（CI 默认） | `cargo test --workspace` | 否；数据用例显示为 **ignored** | push / pull_request |
| full-data（CI 手动/每周） | `PCGEN_REQUIRE_DATA=1 cargo test --workspace --no-fail-fast` | 是；缺失即失败 | `workflow_dispatch` / 每周一 |
| 本地完整检查 | `bash scripts/check.sh` | 有数据时完整，无数据时与 no-data 相同 | 发布或大改前 |

`scripts/check.sh` 依次运行 7 步：`cargo fmt --all -- --check` → `check_architecture.sh`（**64** 条护栏，含 **19** 条 `pcgen-save-migrate` 隔离守卫）→
`cargo clippy --workspace --all-targets -- -D warnings` →
`cargo run -q -p pcgen-import --bin pcgen-validate`（校验 127 catalog / 115 books / 6 profiles）→ `cargo test --workspace`（15 个 crate，完整数据时 **1,432/1,432** 通过）
→ `scripts/test_package.py`（支持 `--full-smoke` 或 `scripts/check.sh --full-smoke` 验证异地离线包与 `/api/health`）→ `scripts/bench_baseline.py --smoke`。根 `Cargo.toml` 的
`[workspace.lints.clippy]` 现已清空（**0** 工作区 Clippy 豁免），工作区生产代码保持 **0** `.unwrap()`、**0** `.expect()`、**0** `unreachable!()`、**0** 生产 `Result<_, String>`（全 15 crate 含 `crates/pcgen-save-migrate/src/**` 源码审计强守卫，已退役 `From<EngineError> for String` 与 `from_legacy`），且 `pcgen-engine/src` 全部 **487 → 0** 对双轨 `foo`/`foo_checked` 兼容壳与 **102 → 0** 个双轨 `*_with_ledger*` 封装方法已彻底清零。

### 1.1 测试基础设施与集成套件组织

- **`crates/pcgen-test-support`**（内部 dev-only workspace crate，`publish = false`）：按 feature 分层共享测试辅助代码，不破坏各 crate 的依赖边界：
  - 默认 feature（仅依赖 `pcgen-core` + `pcgen-ir`）：`record` / `record_with_key` / `record_with_source`、`workspace_root`、`fixture_path`、`require_testdata`、`testdata_root`、`testdata_path`、`rsrd_root`、`rsrd_basics_pcc`、`base_stats`（`pcgen-ir` 的 dev-dependencies 只启用默认 feature，不引入 `pcgen-import` 或 `pcgen-engine`）；
  - `import` feature（增加 `pcgen-import`）：`official_profile_path` / `bahamut_profile_path` / `canonical_35e_profile_path`、`compile_official_pack` / `compile_bahamut_pack` 以及进程内 `OnceLock` 缓存的 `official_pack` / `bahamut_pack` / `rsrd_pack`；
  - `engine-core` feature（增加 `import` + `pcgen-engine-core`）：进程内 `OnceLock<CoreEngine>` 单例 `official_core_engine` / `bahamut_core_engine` / `rsrd_core_engine`、`core_engine_from_records*` 与 `multiclass_draft`；
  - `engine` feature（增加 `engine-core` + `pcgen-engine`）：进程内 `OnceLock<Engine>` 单例 `official_engine` / `bahamut_engine` / `rsrd_engine` 与 `engine_from_records*`。
- **合并与分域集成测试二进制**（全工作区 **15** 个 crate 共 **36** 个集成测试二进制 / **54** 个测试二进制〔含 18 个单元/二进制〕+ **14** 个 doc-test 套件，**1,432** 项测试，减少链接开销并完整保留全部用例）：
  - `pcgen-core`（**186** 项）：145 项单元测试（含无坐标抽象值内核、8 轴 `RuleLens`、`SlotTree`、`StatDAG`、`MechanismIR`、模块化 `encounter_ledger/` 与 `encounter_ledger_mirrors`、`CoreError`、`ExtensionPin`）+ `class_play_serde`（12 项，锁定 11 个 `PlaySection<T>`、**301** 个顶层平铺键及 **52** 个退役顶层键 + **13** 项退役嵌套字段 `deny_unknown_fields` 守卫）+ `creature_body`（7 项，覆盖 `CreatureBody`、`Inherited → Acquired` 非交换 `TemplateTransform`、`Augmented <PriorType>`、`Living Construct`、`Nonability`、`SlotPartition::Traits` ART `SlotTree ⊗` 与 `counts_as` 闭包）+ `fingerprint_stability`（16 项，验证模块化 `fingerprint/` 与 `pcgen-rust/rules/v2` 逐字节稳定）+ `monster_progression`（6 项，验证 `TrueDragonChassis`、6 类 `MonsterChassisKind`、`MonsterAdvancement` HD/体型推进、确定性展开器与 `AdvancedVariant` 指纹稳定）；
  - `pcgen-formula`（**24** 项）：5 项单元测试 + 纯 `std` 集成套件 `tests/formula_eval.rs`（`--test formula_eval`，19 项），覆盖全部运算符优先级/结合性、9 个内建函数、短路求值、解析器与 `i32` 边界、除零/溢出/嵌套深度与长度上限、确定性随机代数恒等式、随机表达式树 oracle 与 token/UTF-8 fuzzing；
  - `pcgen-ir`（**131** 项）：33 项单元测试 + 合并集成套件 `tests/ir_lowering/`（`--test ir_lowering`，98 项）；
  - `pcgen-import`（**97** 项）：47 项单元测试（含无状态 `books::lift`、`books::expand_monsters` 与 `extension_loader`）+ `pcgen-validate` CLI 单测（3 项）+ `tests/creature_body_books.rs`（`--test creature_body_books`，2 项，校验全部 47 份 `races*.toml` 中 1,026 个种族的 `species_family`/`branch_axis` 分类及 `pf1_crb` + `pf1_advanced` 25 个 PF1 种族共 75 项 ART）+ `tests/foundry_import.rs`（`--test foundry_import`，4 项，覆盖 FoundryVTT D35E/PF1 手写与 `pcgen-output` 导出 Actor JSON 双向往返导入及畸形/非角色 JSON fail-closed 拒绝）+ `tests/import_suite/`（`--test import_suite`，29 项，含 `portable_gladpack`，共享 `rsrd_pack()` `OnceLock`）+ `tests/monster_progression_books.rs`（`--test monster_progression_books`，5 项，断言全部 47 份 `races*.toml` / 115 本书中平铺 `monster_age_tier` 为 **0**、全部 28 组参数化声明精确展开为 **224** 条 `progression_ref.is_some()` 种族及 **7** 项 `AdvancedVariant` 独立进阶怪物）+ `tests/toml_books.rs`（`--test toml_books`，7 项，含深度 PF1 Featured Races / Heritages / Traits / Subsystems / UE 与 `extensions/pf1_eitr/` 隔离校验）；
  - `pcgen-engine-core`（**94** 项）：58 项核心单元测试 + `tests/abstract_kernel_and_lenses.rs`（`--test abstract_kernel_and_lenses`，11 项，覆盖 8 轴 `RuleLens`、多模式武器、PF1e/Unchained/混合构筑与隔离扩展包）+ `tests/core_evaluation.rs`（`--test core_evaluation`，3 项）+ `tests/creature_body_engine.rs`（`--test creature_body_engine`，8 项，覆盖 `CreatureBody` 透镜投影〔3.5e 0-CON-HP vs PF1e CHA-to-HP/Fort、LA vs CR〕、无自举时序 `audit_build` 与 `PRERACE` `counts_as`/`species_family`/`serves_as`）+ `tests/domain_and_audit.rs`（`--test domain_and_audit`，8 项，覆盖 8 域 `SnapshotDomain`/`DomainValidity` 依赖级联、原取得等级重训合法性、Domain/Equipment/EquipMod `requirements` 与规则包驱动自发施法已知法术配额）+ `tests/lens_diff.rs`（`--test lens_diff`，3 项，覆盖跨透镜并排差异引擎 `lens_diff` 在 3.5e / PF1 Core / PF1 Unchained / 扩展透镜间的对比）+ `tests/monster_advancement_engine.rs`（`--test monster_advancement_engine`，1 项，覆盖 `advance_draft_creature_body` 与 `CharacterSnapshot::with_monster_advancement` 怪物 HD/体型推进）+ `tests/stat_provenance.rs`（`--test stat_provenance`，2 项，覆盖 `StatDAG` `ChannelSnapshot` 活跃/抑制非叠加加值溯源、`AmplifyBonusType` 与分域隔离 JSON 序列化）；
  - `pcgen-engine` 与 `pcgen-engine-cases`（集成测试二进制保持 4 个）：
    - `pcgen-engine`（**577** 项）：182 项单元测试（含 `MechanismVM`、默认直连 `EncounterLedger` 的全部 15 个领域、拆分子模块后的 `necromancy_parts`/`paladin_parts`/`class_features_parts`/`spirit_shaman_parts`、`NotImplemented` 分级与 SRD 9 档武僧徒手伤害表、`primitives/` 与 `companions/subordinates`+`bond_lifecycle`）+ `tests/engine_rules/`（`--test engine_rules`，129 项）+ `tests/class_registry/`（`--test class_registry`，71 项，按 8 个领域子模块组织，共享 `official_engine()`）+ `tests/subsystems_suite/`（`--test subsystems_suite`，195 项，整合原 `bonus_feat_tables`、`build_history`、`engine_error`〔含全工作区 15 crate 0 `Result<_, String>`、`From<EngineError> for String` 退役、`NotImplemented` 边界回归与 `0` `fn *_with_ledger` 源码审计〕、`engine_pack_immutability`、`m0_subsystems`、`native_database`、`non_vancian_subsystems` 与 `predicates`）；
    - `pcgen-engine-cases`（**11** 项）：1 项单元测试 + `tests/cases_suite/`（`--test cases_suite`，10 项，整合 `joker_case`、`martial_case`、`incarnum_case`、`minmax_verification` 与 `pf1_golden_builds` **15** 个 PF1/混版黄金构筑）；
  - `pcgen-builder`（**72** 项）：53 项单元测试（100% 纯当前 `SAVE_SCHEMA = 3`）+ `tests/ancestry_and_templates.rs`（`--test ancestry_and_templates`，6 项，覆盖 `group_races_by_family`、`group_progression_tiers`、`progression_ref` 传递与 `AdvancedVariant` 隔离、ART `SlotTree ⊗` 预览与冲突校验及有序 `Inherited → Acquired` `CreatureBody` 预览）+ `tests/pf1_fcb_and_archetypes.rs`（`--test pf1_fcb_and_archetypes`，4 项，覆盖交互式分数 FCB 与 `SlotTree ⊗` 变体冲突检测）+ `tests/repository_integration.rs`（`--test repository_integration`，9 项，覆盖跨进程 `flock`、并发写入串行化、`save` vs `replace_current`、undo/redo/`restore_version`、非法 ID 拒绝、bundle 往返与原子替换恢复）；
  - `pcgen-save-migrate`（**13** 项）：2 项库单测 + 0 项二进制单测 + `tests/ancestry_migration_integration.rs`（`--test ancestry_migration_integration`，3 项，覆盖旧版巫妖 `class_play` 幂等迁移至 `acquired_templates`、去重与 fail-closed）+ `tests/save_migration_integration.rs`（`--test save_migration_integration`，8 项，覆盖 `SAVE_SCHEMA 1/2/3` 确定性上升转换、全部 **65/65** 项退役 `ClassPlay` 遭遇镜像无损迁移至 `EncounterLedger`、权威账本优先级、纯 `pcgen-builder` 重载一致性与畸形镜像 fail-closed）；
  - `pcgen-output`（**22** 项）：3 项单元测试 + `tests/render_smoke.rs`（`--test render_smoke`，5 项）+ `tests/formats_and_domains.rs`（`--test formats_and_domains`，14 项，覆盖透镜与 `CreatureBody` 感知 7 格式渲染〔含 `—` `Nonability`、参数化 `progression_ref` 与 `AdvancedVariant`、`Augmented` 亚种、激活 ART、有序模板〕、分域快照、`Statblock`、`FoundryVtt` D35E/PF1 JSON 与 `@media print` 样式）；
  - `pcgen-tex`（**29** 项）：15 项单元测试 + `tests/sheet_integration.rs`（`--test sheet_integration`，14 项，覆盖 `build_sheet_extras`、Neo-Arcane / Ink-Saver 4+ 页零 TikZ LuaLaTeX 渲染、真实溢出续页附录 `pages/appendix.rs`、CJK/OpenType 字体回退、PF1 条带、第 1 页 `StatDAG` AC/豁免溯源、第 1/4 页 `Nonability` `—` / 参数化 `progression_ref` & `Advanced` 副标题与徽章 / `Augmented` / ART / `counts_as` / `species_family` / 有序模板、SHA-256 确定性与 `SnapshotDomain` 抑制一致性）；
  - `pcgen-cli`（**39** 项）：14 项单测 + `tests/cli_validation.rs`（`--test cli_validation`，25 项，含 `compare-lenses`、`import-foundry`〔D35E & PF1〕、全部 5 个 `play {status,rest,wield,flex,aura}` 子命令、`batch-export`、`migrate-save`、`list-races [--include-monsters]`〔参数化怪物底盘分组与 `advanced_variant` 标注〕、`--racial-trait`、`--acquired-template <ID>@<LEVEL>`、`--format tex|pdf`、`--theme`、`--lens`、`--extension`、`statblock`/`foundry-vtt` D35E/PF1、分数 FCB〔`--fcb`〕与 `SlotTree ⊗` 变体冲突预览〔`--archetype` / `level-up --preview`〕）；
  - `pcgen-transpile`（**4** 项）：0 项库单测 + `tests/equivalence.rs`（4 项）；
  - `pcgen-test-support`（**8** 项）：8 项单元测试；
  - `pcgen-web`（**125** 项）：46 项库单测（含全站 `FormError`/`FormResult` 与统一 `DecisionStatus` 徽章测试）+ 6 项二进制单测 + `tests/async_and_curated_security.rs`（5 项）+ `tests/tex_and_lens_e2e.rs`（14 项，覆盖 `/lens-diff` 零 JS 跨透镜并排对比、FoundryVTT PF1/D35E Actor JSON 经 `POST /api/characters/import-foundry` 与 `/build` 导入直出 `/characters/{id}/export/tex`、`/characters/{id}/export/{tex,pdf}`、`/build` 与 `/editor` 两级「Species Family → Branch」选择器、参数化底盘/档位标签与 `Advanced` 徽章、PF1 ART `SlotTree ⊗` 冲突徽章、有序 Inherited/Acquired 模板与 `CreatureBody` 卡片、含 `progression_ref` 的 `/api/options/races`、`/build` `HorizonLens` 覆写、交互式分数 FCB、变体 `SlotTree ⊗` 冲突预览、`WieldTopology` 切换、Martial Flexibility、Shaman 每日重绑、Skald `AuraConsent` 矩阵与扩展包挂载）+ `tests/web_smoke.rs`（43 项）+ `tests/wave3_ux_e2e.rs`（11 项，覆盖 `/` 零 JS `<details>` `StatDAG` 溯源条带、实时 `/class-play` 经 `PlayResult::apply_to` 原子提交 `EncounterLedger` 并即时反映至 `/play-cards` 与 `/characters/{id}/export/tex`、HTML `/undo`/`/redo`/`/history/restore`、分域快照横幅、服务端分页、`/api/export` `statblock`/`foundry-vtt` 与 ARIA/打印样式）。

## 2. 数据依赖用例如何标记

项目默认规则集为仓内自包含的模块化 RAW TOML 规则库（`data/books/` +
`data/profiles/wotc_official.toml`，支持本地缓存 `GLADPK02` 与可移植捆绑快照 `GLADPK03`），原 `data/rules/*.rules.json` 已退役。
`pcgen-core`（`fingerprint_stability`、`class_play_serde`、`creature_body`、`monster_progression`）、`pcgen-formula`（`formula_eval`）、`pcgen-import`（`toml_books`、`creature_body_books`、`foundry_import`、`monster_progression_books` 及 `import_suite` 中的 `portable_gladpack` 等）、`pcgen-engine-core`（`--lib`、`abstract_kernel_and_lenses`、`core_evaluation`、`creature_body_engine`、`domain_and_audit`、`lens_diff`、`monster_advancement_engine`、`stat_provenance`）、`pcgen-engine-cases`（`cases_suite`，覆盖 78 个 MinMax 构筑断言、15 个 PF1/混版黄金构筑与三大极端案例）、`pcgen-builder`（`--lib`、`ancestry_and_templates`、`pf1_fcb_and_archetypes`、`repository_integration`）、`pcgen-save-migrate`（`--lib`、`ancestry_migration_integration`、`save_migration_integration`）、`pcgen-output`（`--lib`、`render_smoke`、`formats_and_domains`）、`pcgen-tex`（`--lib`、`sheet_integration`）、`pcgen-cli`（`cli_validation`）、`pcgen-web` 全量测试（`web_smoke`、`async_and_curated_security`、`wave3_ux_e2e`、`tex_and_lens_e2e`）、以及 `pcgen-engine` 的 `class_registry` 与 `subsystems_suite` 中的原生规则子模块均不再依赖 `../raw/pcgen-master`。

仅少量面向旧版 PCGen `.pcc`/`.lst` 数据包的兼容/等价测试仍依赖外部
`../raw/pcgen-master` 快照：

- `crates/pcgen-engine/build.rs` 检测
  `<仓库>/../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc`，
  存在时设置 `cfg(pcgen_testdata)`。
- 需要外部 `.pcc`/`.lst` 数据的用例写成
  `#[cfg_attr(not(pcgen_testdata), ignore = "requires ../raw/pcgen-master PCGen data")]`，
  无数据时在报告中显示为 *ignored*，而不是失败或"假通过"。
- 直接读取 RSRD 的辅助函数（由 `pcgen-test-support` 统一提供，供 `engine_rules::turning_rules` 等复用）按以下顺序查找数据：
  `PCGEN_TESTDATA_DIR` → `<仓库>/../raw/pcgen-master` → `<仓库>/raw/pcgen-master`；
  找到数据但编译失败时**直接失败**，不再当作"缺数据"跳过。
- `PCGEN_REQUIRE_DATA=1`：强制打开 `cfg(pcgen_testdata)`，缺数据即失败。
  full-data job 使用它。

新增需要外部 `.pcc`/`.lst` 数据的兼容测试时，必须加上同样的 `cfg_attr`，否则 CI 会变红。

## 3. CI

`.github/workflows/ci.yml`：

- **no-data**（`ubuntu-latest`）：**64** 条架构护栏、fmt、零豁免 clippy、`cargo test --workspace`（15 个 crate）、CLI 与 `pcgen-save-migrate` smoke、
  mini import smoke、`pcgen-validate`（校验全部 127 catalog / 115 books / 6 profiles）、异地 `GLADPK03` 预编译往返（临时目录 `pcgen-validate --precompile` → 校验 `GLADPK03` 魔数 → 迁移目录 → `PCGEN_PACK_CACHE_DIR=off pcgen-validate`，同时覆盖 `wotc_official` 与 `pf1_core`）、`python3 scripts/bench_baseline.py --smoke`（冷启动 vs `GLADPK03` 耗时、CLI 评估耗时与可选 `dist/bin` 体积预算校验）、`test_package.py`（默认快速 dry-run + 四二进制离线包布局/工作流校验；本地与发布自检支持 `python3 scripts/test_package.py --full-smoke` 异地解压离线包校验 `pf1_core.gladpack`/`wotc_official.gladpack` 与 `pcgen-web` `/api/health`）。
- **windows-check**（`windows-latest`）：校验 Windows 路径规范、跨进程文件锁与 `.gladpack` 兼容性，运行 `cargo test -p pcgen-core -p pcgen-formula -p pcgen-ir -p pcgen-import -p pcgen-engine-core -p pcgen-builder -p pcgen-save-migrate -p pcgen-output -p pcgen-transpile -p pcgen-cli`、`cargo test -p pcgen-tex --lib`、`pcgen-validate` 与 `python scripts/test_package.py`。
- **full-data**：把本仓库检出到 `<ws>/pcgen-rust`，把 `PCGen/pcgen`
  （默认 `master`，可在手动触发时指定 ref）稀疏检出 `data` 与 `system` 到
  `<ws>/raw/pcgen-master`，然后在 `PCGEN_REQUIRE_DATA=1` 下运行全部测试与
  打包 dry-run。
  - 注意：本地快照与上游某个 ref 未必逐字节一致；若 full-data job 因数据
    差异失败，应先确认本地快照对应的上游 commit 并固定 ref。该 job 尚未在
    GitHub 上实际跑过。
- **release**（`.github/workflows/release.yml`，`v*` tag 或手动 `workflow_dispatch` 触发）：在 `ubuntu-latest`（`linux-x86_64`）与 `windows-latest`（`windows-x86_64`）双平台以 `RUSTUP_TOOLCHAIN=1.98.0` 与 `[profile.dist]` 构建 `pcgen-web` + `pcgen-validate`，执行 `pcgen-validate`、`package_release.py --profile dist --platform-tag <platform> --zip`（含 `GLADPK03` 预编译）、异地解压冒烟（`PCGEN_PACK_CACHE_DIR=off pcgen-validate`）并上传 zip 与 `SHA256SUMS`。
- 工具链：CI 通过 `RUSTUP_TOOLCHAIN=1.98.0` 固定为本地验证版本；
  `rust-toolchain.toml` 仍写 `stable`，以免离线机器触发下载。

## 4. 本地模拟 no-data CI

```bash
git clone -q . .cache/ci-sim/repo        # .cache/ 已在 .gitignore 中
cd .cache/ci-sim/repo
bash scripts/cargo-safe.sh test --workspace   # 旁边没有 ../raw → 与 CI 相同
python3 scripts/test_package.py
```

## 5. 本机构建设置

lld 链接器、`jobs = 8`、`RUST_TEST_THREADS = 8` 属于本机配置，放在
`~/.cargo/config.toml`，不放进仓库的 `.cargo/config.toml`（CI 机器没有该
工具链路径）。`scripts/cargo-safe.sh` 用 `flock` 串行化多 agent 并发的
cargo 调用，本地默认 `--offline`，在 `CI` 环境变量存在时联网。

## 6. 规则回归的最小集合

修改共享施法/豁免/构建逻辑时，至少运行：

```bash
cargo test -p pcgen-core --test fingerprint_stability --test class_play_serde --test creature_body --test monster_progression
cargo test -p pcgen-formula --test formula_eval
cargo test -p pcgen-import --test import_suite --test foundry_import --test toml_books --test creature_body_books --test monster_progression_books
cargo test -p pcgen-ir --test ir_lowering
cargo test -p pcgen-engine-core
cargo test -p pcgen-engine --test subsystems_suite --test engine_rules
cargo test -p pcgen-engine --test class_registry spell_saves   # 豁免路径一致性
cargo test -p pcgen-engine-cases --test cases_suite
cargo test -p pcgen-builder --test ancestry_and_templates --test pf1_fcb_and_archetypes --test repository_integration
cargo test -p pcgen-save-migrate
cargo test -p pcgen-output
cargo test -p pcgen-tex
cargo test -p pcgen-cli --test cli_validation
cargo test -p pcgen-web --test web_smoke --test async_and_curated_security --test wave3_ux_e2e --test tex_and_lens_e2e
python3 scripts/test_package.py --full-smoke
python3 scripts/bench_baseline.py --smoke
```

## 7. tag 直方图与工作清单

`import-report` 现在输出 `coverage.unsupported_by_tag` / `legacy_by_tag`：

```bash
cargo run -q -p pcgen-cli -- import-report <pcc> --json
cargo run -q -p pcgen-cli -- import-report <pcc> --histogram --top 40
```

`import-report` 输出三类直方图：

- `legacy_allowlisted_by_tag`：展示 / 元数据 / 暂不处理的 tag，**不计入分母**
- `legacy_pending_by_tag`：真正待迁移的语义 tag
- `unsupported_pending_by_tag` / `unsupported_allowlisted_by_tag`：
  lowering 拒绝的 tag 也按同一规则分桶

分类由 `pcgen-core/src/tagclass.rs` 的 `ALLOWLISTED_TAGS` 决定，未列入者
一律视为待迁移。以下口径原由已删除的 `coverage_gate.py` 断言，现仅作为
`import-report` 输出的解读说明：
`legacy_allowlisted + legacy_pending == legacy_tags`、
`unsupported_allowlisted + unsupported_pending == unsupported_tags`，
并打印
`semantic_completion = lowered / (lowered + legacy_pending + unsupported_pending)`。

### 7.1 验收数据集

产品范围覆盖 3.0 / 3.5e，单一数据集不足以代表完成度，因此固定三个口径：

| 数据集 | 入口 | 角色 |
|---|---|---|
| **DS-3E** | `data/3e/wizards_of_the_coast/srd/basics/srdbasic.pcc` | 回归代理（变化快、便于定位） |
| **DS-35E** | `data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc` | **主验收**（3.5e 主数据集） |
| **DS-PSI** | `data/35e/wizards_of_the_coast/rsrd/psionics/_rsrd_psionics.pcc` | 灵能验收（power points / manifester level / `psionic_effects`） |
| DS-FULL | `_revised_system_reference_document.pcc` | 信息性全量报告，不设门禁 |

KIT / COMPANIONMOD / 怪物记录**均在范围内**（见 `PRODUCT_SCOPE.md`），
因此 DS-35E 分母不排除这些 category；`OPTION` / `LOOKUP` 等若判定为
展示 / 编辑器元数据，应通过 `tagclass.rs` 的 allowlist 显式改判，
而不是调分母。

### 7.2 coverage 非回归基线（历史，当前无门禁）

> `coverage_gate.py` 已删除，下列断言**目前没有任何脚本执行**；
> `coverage_baseline.json` 仅保留作参考。若需要恢复，应作为 full-data job
> 的一个步骤重新实现。

`tests/fixtures/coverage/coverage_baseline.json` 冻结两个数据集的关键计数与
**逐 tag 的 pending 次数**。原门禁对每个数据集断言：

- `entities` / `tag_occurrences` / `lowered_effects` 不得低于基线；
- `semantic_pending` 不得高于基线，`semantic_completion` 不得低于基线；
- **任何一个 tag 的 pending 次数不得增加**。

允许的改动方向是 lower / allowlist / 桶间改判（legacy ↔ unsupported）；
只有经过评审、有意接受的回归才可以用
`python3 scripts/coverage_gate.py --write-coverage-baseline` 重新冻结基线。
数据版本升级时 baseline 的 `data_ref` 必须与
`scripts/testdata.lock.json` 一致，否则门禁打印告警。

`docs/archive/TAG_WORKLIST.md` 由 DS-3E 生成，当前
`unsupported_pending=0`、`legacy_pending=0`，三个数据集的
`semantic_completion` 均为 **100.0%**。

每个 pending tag 的 owner 划分见 [`docs/archive/TAG_TRIAGE.md`](archive/TAG_TRIAGE.md)：
8 个展示/角色生成 tag 已改判 allowlist，其余全部归入 P4 任务；
DS-35E 的 KIT 主瓶颈已由 `P4-KIT-1` 声明式 typed 导入解决；
设计结论见 [`archive/P4_KIT0_DESIGN.md`](archive/P4_KIT0_DESIGN.md)：声明式导入优先，运行时
随机展开单独立项。口径修正后，当前 DS-35E `semantic_completion`
约 **100.0%**，DS-3E 约 **100.0%**，DS-PSI 约 **100.0%**；三个数据集
unsupported pending 均为 0，且 gate 已显式检查该值。

## 8. 架构护栏

依赖方向（与 `scripts/check_architecture.sh` 一致）：

```text
pcgen-import  ->  pcgen-ir  ->  pcgen-core  <-  pcgen-engine-core  <-  pcgen-engine  <-  pcgen-engine-cases
                                                      ^
                     pcgen-builder (<- pcgen-save-migrate) / pcgen-cli / pcgen-output / pcgen-tex
```

`scripts/check.sh` 与 CI 都会运行 `check_architecture.sh`（共 **64** 条护栏，含 **19** 条 `pcgen-save-migrate` 隔离守卫）。`cargo tree`
失败或输出为空时现在判为 **FAIL**（以前会静默 SKIP）。检查内容：

1. `pcgen-engine-core`、`pcgen-engine`、`pcgen-engine-cases`、`pcgen-ir` 的生产依赖树不含 `pcgen-import`
2. `pcgen-engine-core`、`pcgen-engine` 与 `pcgen-engine-cases` 的生产依赖树不含 `pcgen-ir`（运行时只读 `pcgen_core::CompiledRulePack`）
3. `pcgen-engine-core` / `pcgen-engine` / `pcgen-engine-cases` 含 `pcgen-core`，`pcgen-engine` 含 `pcgen-engine-core`，`pcgen-engine-cases` 含 `pcgen-engine-core` 与 `pcgen-engine`，`pcgen-import` 含 `pcgen-ir`
4. `pcgen-builder`、`pcgen-cli`、`pcgen-output` 的生产依赖树仅含 `pcgen-engine-core`、**不含** `pcgen-engine` 与 `pcgen-engine-cases`（避免 ~124k LOC 遭遇动作与案例夹具进入构建图）；`pcgen-engine` 与 `pcgen-engine-core` 同样**不含** `pcgen-engine-cases`
5. `pcgen-tex` 叶子隔离：只读 LuaLaTeX/PDF 导出 crate 严格仅依赖 `pcgen-core` 与 `pcgen-engine-core`（不含 `pcgen-engine` / `pcgen-engine-cases` / `pcgen-import` / `pcgen-ir` / `pcgen-output` / `pcgen-builder` / `pcgen-web` / `pcgen-cli`），且上述核心/引擎/导入/IR/输出/构建 crate 均不得反向依赖 `pcgen-tex`
6. `pcgen-engine-core/src`、`pcgen-engine/src` 与 `pcgen-engine-cases/src` 源码均不出现 `"RACE"` / `"CLASS_LEVEL"` / `"EQUIPMENT"` / `"PCSTAT"`
   等原始 category 字符串分支（应使用 `pcgen_core::EntityCategory` / `ChoiceKind`）
7. `PcgDraft` 数据类型定义在 `pcgen-ir`，而非 `pcgen-import`
8. `pcgen-engine-core/src`、`pcgen-engine/src` 与 `pcgen-engine-cases/src` 源码（去掉注释后）均不解释 PCGen 语法（`classlevel`、`"PRE…:"`、`"BONUS:"` 等）
9. 核心纯净守卫：`crates/*/src` 生产源码、`crates/pcgen-core/src` 全文件及核心 `data/` 均零 `"ext:` / `ext:<pack>:` 外部扩展引用，外部扩展严格隔离于 `extensions/<pack_id>/`
10. 外置旧存档迁移隔离（19 条检查）：`pcgen-save-migrate` 仅依赖 `pcgen-core`、`pcgen-engine-core` 与 `pcgen-builder`（不含 `pcgen-engine` / `pcgen-engine-cases` / `pcgen-import` / `pcgen-ir` / `pcgen-tex` / `pcgen-web` / `pcgen-cli`）；全部 7 个纯当前 schema crate（`pcgen-core` / `pcgen-engine-core` / `pcgen-engine` / `pcgen-builder` / `pcgen-output` / `pcgen-tex` / `pcgen-import`）的生产依赖树与 `Cargo.toml` 均不得依赖 `pcgen-save-migrate`，其源码中严禁出现 `LEGACY_SAVE_SCHEMA` 或 `upcast_legacy_class_play` 符号
