# M9 打包与朋友试用

## 1. 构建发布包

在 `pcgen-rust` 目录：

```bash
# 默认以 [profile.dist]（ThinLTO + opt-level="s" + codegen-units=1 + strip="symbols"）
# 打出自包含 RAW TOML 发布包，并自动预编译可移植 GLADPK03 .gladpack 快照（无需外部数据）
python3 scripts/package_release.py --profile dist --zip

# 如需指定平台标签、回退到 release profile 或跳过预编译：
python3 scripts/package_release.py --profile dist --platform-tag linux-x86_64 --zip
python3 scripts/package_release.py --profile release --no-precompile --zip

# 如需额外附带旧版 PCGen RSRD/SRD `.pcc` 数据包：
python3 scripts/package_release.py --profile dist --packs rsrd35,srd30 --zip

# 单独预编译可移植 GLADPK03 快照（相对 POSIX 路径 + FNV-1a 内容哈希，零宿主机绝对路径）：
cargo run --release -p pcgen-import --bin pcgen-validate -- --precompile-all
cargo run --release -p pcgen-import --bin pcgen-validate -- --precompile data/profiles/wotc_official.toml
```

它会：

1. 构建 `pcgen-web` 与 `pcgen-validate`（默认 `--profile dist`，产物位于 `target/dist/`；若未显式指定且缺少 `dist` 产物可平滑回退 `release`；也可用 `bash scripts/build-web.sh --dist` / `GLADIUS_PROFILE=dist` 单独刷新本地滚动二进制）；
2. 复制 `run-web.sh` / `run-web.bat` 与 `LICENSE` / `NOTICE.md` / 文档；
3. 复制仓内自包含 RAW TOML 规则库（`data/books/`、`data/profiles/`、`data/catalog/`、`data/conversions/`，跳过残留 `*.gladpack`，除非传入 `--no-raw-toml`）；
4. 调用 `pcgen-validate --precompile-dir` 为 `data/profiles/*.toml` 生成同目录可移植 `GLADPK03` `*.gladpack` 快照（除非传入 `--no-precompile`），并在 `release.json` 记录 `profile`、`platform_tag` 与 `precompiled_gladpacks`；
5. 若显式传入 `--packs`，调用 `package_datapack.py` 生成旧版 `data/packs/<id>/`；
6. 创建 `characters/` 与 `release.json`；
7. 可选打成带平台标签的 zip 并输出 `dist/SHA256SUMS`。

产物目录：`dist/pcgen-rust-web/`。GitHub Actions 双平台发布流水线位于 `.github/workflows/release.yml`（监听 `v*` tag 与手动 `workflow_dispatch`，自动构建 `linux-x86_64` 与 `windows-x86_64` 产物、校验 `GLADPK03` 与异地解压冒烟并上传 zip + `SHA256SUMS`）；日常 CI（`.github/workflows/ci.yml`）亦包含 `windows-check` 兼容任务、Linux 异地 `GLADPK03` 预编译往返与 `python3 scripts/bench_baseline.py --smoke`。

最新本地 `[profile.dist]` 滚动二进制实测（`bash scripts/build-web.sh --dist`，经 `./dist/bin/pcgen-validate` 验证 125 catalog / 113 books / 3 profiles 与 `python3 scripts/bench_baseline.py --smoke` 通过）：

- `dist/bin/pcgen-web`：**46.62 MiB**（48,884,224 字节；预算上限 55.00 MiB，余量 +8.38 MiB）
- `dist/bin/pcgen-validate`：**12.37 MiB**（12,969,400 字节；预算上限 18.00 MiB，余量 +5.63 MiB）
- `GLADPK03` 预编译加载（`wotc_official`，4,741.4 KiB）：**215.64 ms** vs 冷 RAW TOML **1,151.08 ms**（**5.34x** 加速）

## 2. 朋友使用方式

> **平台注意**：发布包必须与操作系统匹配。Linux 环境构建的发布包仅含 Linux 二进制；
> Windows 用户需要拿到在 Windows 上执行 `scripts/package_release.py` 生成的
> 发布包（内含 `pcgen-web.exe`）。否则 `run-web.bat` 会提示找不到 `pcgen-web.exe`。

Windows：

1. 解压 Windows 版发布包；
2. 双击 `run-web.bat`；
3. 浏览器打开 `http://127.0.0.1:8787`；
4. 在 “Create character” 区域建卡；
5. 角色保存在解压目录下的 `characters/`；
6. “Print sheet” 可打印 HTML 角色卡。

Linux / macOS：

```bash
./run-web.sh
# 也可透传参数，例如在局域网或 WSL IP 上放行指定主机：
PCGEN_WEB_ADDR=0.0.0.0:8787 ./run-web.sh --allow-host 172.20.10.5
```

## 3. 规则数据与数据包

发布包默认内置自包含的模块化 RAW TOML 规则库：

- `data/profiles/wotc_official.toml`（默认，WotC 3.5e/3.0e + Dragon Magazine）
- `data/profiles/wotc_canonical_35e.toml`（严格 3.5e Canonical）
- `data/profiles/bahamut_inclusive.toml`（含第三方 OGL 与 Homebrew）

`run-web.sh` / `run-web.bat` 默认优先使用同目录下的自包含 RAW TOML 规则库。如需切换至额外打包的旧版 PCGen 3.0 SRD 数据包，可设置：

```bash
PCGEN_DATA_ROOT=./data/packs/srd30 ./run-web.sh
```

## 4. 存档与导出

- 原生角色保存在发布目录下的 `characters/*.json`；HTML 变更表单（`/build`、`/class-play`、`/spellcasting`、`/editor`、`/workbench/school`）、JSON API 与 CLI 均写入 `characters/.history/<id>/`，支持 Web 页面零 JS 撤销/重做/历史回溯（`/undo`、`/redo`、`/history/restore`）及跨进程文件锁安全并发；
- Web 页面可导入当前 `.pcg` 为原生角色；
- 可导出 `.pcg` 供 PCGen 使用，亦支持通过 CLI（`--format statblock|foundry-vtt`）、Web `/api/export` 与首页直链导出 **D&D 3.5e Statblock** 文本及 **Foundry VTT (D35E)** Actor JSON（以及 text/Markdown/CSV/JSON/HTML）；
- 角色卡与工作台内置黑白打印友好的 `@media print` 样式，可直接在浏览器打印为 PDF。

## 5. 已知限制（beta）

- 不支持 Pathfinder（结果级）/ Modern；
- 不支持随机 KIT；
- 装备购买与官方 output sheet 兼容仍在收敛；
- 预编译发布包内置同目录可移植 `GLADPK03` `.gladpack` 快照（基于相对 POSIX 路径与 FNV-1a 内容哈希，支持跨目录/跨机器零等待秒开；若手动修改 TOML 或新增书目会自动失效重编译并写入本地 `GLADPK02` 用户缓存）；未预编译时首次加载需要数秒编译；
- 附带旧版 PCGen 数据包分发时需遵守 OGL 1.0a / PCGen 数据条款：`package_datapack.py` 会在包根写入 `NOTICE.md`（含必须保留的 OGL §15 署名与商标声明），OGL 全文随数据树一同复制（`rsrd35` 为 `data/35e/wizards_of_the_coast/rsrd/OGL.txt`，`srd30` 为 `data/3e/wizards_of_the_coast/srd/OGL.txt`）。仓库自身的许可划分见 [`NOTICE.md`](../NOTICE.md)。

## 6. 故障排查

- 端口 8787 被占用：设置 `PCGEN_WEB_ADDR=127.0.0.1:8788`；
- 从其他地址（WSL IP、局域网）访问返回 403：服务默认只接受回环 Host，用 `PCGEN_WEB_ADDR=0.0.0.0:8787` 加 `--allow-host <IP或主机名>`（或 `PCGEN_WEB_ALLOWED_HOSTS=a,b`）显式放行；服务无认证，仅限可信网络；
- 启动后浏览器没自动打开：手动访问 `http://127.0.0.1:8787`；
- 找不到规则数据：确认发布包内存在 `data/profiles/wotc_official.toml`，或显式设置 `PCGEN_DATA_ROOT`；
- 找不到二进制：先运行 `bash scripts/build-web.sh --dist`（或 `cargo build --profile dist -p pcgen-web` / `cargo build --release -p pcgen-web`）。
