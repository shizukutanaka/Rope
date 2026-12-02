# Rope アーキテクチャ

*6 core モジュール — 旧 122 モジュールから -95%*

> **2026-12-02 更新**: 金銭のやり取りに関わる `ecash` core モジュールと
> `net/cashu_mint` I/O 層は製品判断により削除された。Rope は GPU の貸し借り、
> 発見、信頼、TEE プライバシー、セッションだけを対象とし、支払い・課金・精算は
> アーキテクチャの対象外。

---

## 全体図

```
┌─────────────────────────────────────────────────────┐
│  CLI (main.rs, 613 行 — lib.rs 経由で下記を利用)      │
│                                                     │
│  rope          → first_run (wow moment)             │
│  rope pair     → pair + session (mDNS / QR / Noise) │
│  rope run MODEL → intent (resolve → plan)           │
│  rope earn     → pair + session                     │
│                                                     │
├─────────────────────────────────────────────────────┤
│  core/ (pure state machine, I/O なし)               │
│                                                     │
│  ┌───────────┐  ┌───────────┐  ┌───────────────┐   │
│  │ first_run │──│   pair    │──│ confidential  │   │
│  │ (9 stage) │  │ (mDNS/QR) │  │ (TEE attest)  │   │
│  └─────┬─────┘  └─────┬─────┘  └───────────────┘   │
│        │              │                              │
│  ┌─────▼─────┐  ┌─────▼─────┐                       │
│  │  intent   │  │  session  │                       │
│  │ (resolve) │  │ (lifecycle)│                       │
│  └───────────┘  └───────────┘                       │
│                                                     │
│  ┌───────────────────────────────────────────────┐  │
│  │              config (鍵, 設定, ディレクトリ)     │  │
│  └───────────────────────────────────────────────┘  │
│                                                     │
└─────────────────────────────────────────────────────┘
```

実ネットワーク I/O 層は現在未配線。v0.3 での候補は
`discovery.rs` / `noise.rs` / `gpu.rs` など。実装手順は
[`P2P_IMPLEMENTATION_READINESS.md`](P2P_IMPLEMENTATION_READINESS.md) を参照。

---

## モジュール一覧 (6 core)

### core/ — pure state machine

| モジュール | 行数 | テスト | 責務 |
|-----------|-----:|------:|------|
| **config** | 690 | 15 | 鍵生成 (Ed25519), 設定, ディレクトリ管理, プロセス間ロック |
| **pair** | 2,538 | 48 | ピア発見 (mDNS/BT/QR/DHT), Noise XX/IK 握手 (状態機械のみ、実鍵交換は v0.3), 信頼ストア, QR nonce リプレイ防止 |
| **session** | 872 | 22 | セッション状態機械, verify code, panic stop, capability token |
| **confidential** | 1,472 | 30 | TEE attestation (H100/H200/Blackwell), 暗号セッション, ポリシー鮮度検証 |
| **intent** | 1,835 | 37 | Intent → ExecutionPlan 解決, 遅延/プライバシー/エネルギー制約 |
| **first_run** | 1,079 | 19 | 60秒 wow moment (9 stage state machine) |
| **core/mod.rs** | 57 | 1 | モジュール公開と共通ユーティリティ |

### 統合層

| ファイル | 行数 | テスト | 責務 |
|---------|-----:|------:|------|
| **lib.rs** | 13 | — | `core` を公開するライブラリクレート境界。examples/ 及び外部から `use rope::core::...` で利用可能 |
| **main.rs** | 613 | 13 | CLI 引数解析, 4 動詞ルーティング, 統合テスト。`lib.rs` を経由して core を利用 |

合計: 185 テスト (`cargo test`、2026-12-02 時点の作業ツリー)

---

## 設計原則

### Apple 流分離

```
core/ は Foundation — 型, 状態遷移, 検証ロジック
(将来の net/ は AppKit — HTTP, ソケット, wire 形式)
main.rs は アプリ   — CLI 引数解析, 合成, 出力
```

core は `reqwest` も `tokio` も import しない。pure sync Rust。
テスト時に I/O モック不要。

### Carmack / Martin / Pike

- **Carmack**: HashMap/Vec 中心、trait 最小化、enum state machine
- **Martin**: 単一責任 (1 モジュール = 1 責務)、Open/Closed
- **Pike**: anyhow::Result 統一、明示的 async なし (core 全域 sync)

---

## 状態機械マップ

### first_run (9 stage)

```
Welcome → IdentityReady → Discovering → Paired
  → AttestVerified → DemoIntentCreated → DemoCompleted
  → Finale → Done
       ↘ (任意地点から) Aborted
```

### pair / handshake (5 state)

```
Initializing → EphemeralSent → ResponderIdentified → Established
  ↘ Failed / TimedOut (終端, advance 拒否)
```

### session (5 state)

```
Idle → Waiting → Connected → Active → Terminated
  ↘ (Idle以外から) Terminated
```

---

## データフロー (60 秒デモ)

```
1. rope                    → first_run::new()
2. 鍵確認                  → config::init()
3. ピア探索                 → pair::record_discovery()
4. 握手                    → pair::begin_handshake() → advance × 3
5. TEE 検証                → confidential::perform_attestation()
6. Intent 構築             → intent::submit() + resolve()
7. (demo) haiku 表示       → first_run::sample_haiku_response()
8. 完了画面                → first_run::format_welcome_letter()
```

実際のピア探索・鍵交換・推論実行は未配線であり、上記は状態機械レベルの流れ。

---

## ディレクトリ構造

```
rope/
├── Cargo.toml
├── LICENSE             # MIT
├── README.md
├── CLAUDE.md           # AI エージェント (Opus/Sonnet) 向け作業指示書
├── CHANGELOG.md        # 変更履歴 (SemVer)
├── CONTRIBUTING.md    # 貢献ガイド (設計原則, 品質ゲート, テスト方針)
├── SECURITY.md         # 暗号学的成熟度の開示 (本物/プレースホルダの分離), 信頼モデル
├── .gitignore
├── src/
│   ├── main.rs         # CLI (613 行, 4 動詞。lib.rs 経由で core を利用)
│   ├── lib.rs          # ライブラリクレート境界 (pub mod core;)
│   └── core/
│       ├── mod.rs
│       ├── config.rs
│       ├── pair.rs
│       ├── session.rs
│       ├── confidential.rs
│       ├── intent.rs
│       └── first_run.rs
├── docs/
│   ├── ARCHITECTURE.md              # この文書
│   ├── ASSESSMENT.md                # 長所/短所/改善点の評価
│   ├── RESEARCH_IMPROVEMENTS.md     # 同種ソフト・arXiv 調査の優先度バックログ (2026-06-05)
│   ├── RESEARCH_UPDATE_2026-07.md   # 上記の1ヶ月差分アップデート
│   ├── CATEGORY_RESEARCH.md         # カテゴリ別調査
│   ├── IMPROVEMENT_SYNTHESIS.md     # v0.3 統合改善案
│   ├── REACHABILITY_AUDIT.md        # #![allow(dead_code)] 配下関数の到達可能性監査
│   ├── SURPLUS_AND_GAPS.md          # 過剰/不足を機械可読形式で一覧化 (AIエージェント向け)
│   ├── FIRST_PRINCIPLES_AUDIT.md    # 製品定義の公理から機能の要否を演繹した監査
│   └── P2P_IMPLEMENTATION_READINESS.md  # 実P2P結線の実行手順書 (libp2p/Iroh比較)
└── examples/
    ├── quickstart.sh
    └── library_usage.rs
```
