# Rope 機能地図 (FEATURE-MAP)

測定対象: `rope 0.2.14`、基準コミット `7b09f1aa6ab42f8f820c0325d304ae64e5f757d0`。
測定日: 2026-12-14。環境: Linux x86_64、rustc 1.99.1、`cargo build` で作った
`target/debug/rope`。実行時間は `$HOME` を一時ディレクトリにした 10 回実行の中央値。
**CLI は現状、実 P2P 通信・実 Noise 鍵交換・実 GPU 推論を行わない**。
以下の「動作」は、明示しない限りローカル状態機械・永続化・表示が終了コード 0 で
完了した意味であり、他人 GPU での推論成功を意味しない。

---

## 1. 機能一覧

### 1.1 CLI から到達する機能

| 機能 | 到達方法 | 識別子 (実在確認済) | 実測状態 / 備考 |
|---|---|---|---|
| 初回体験 (60 秒デモ表示) | `rope` (引数なし、初回のみ) | `run_first_run`, `FirstRunOrchestrator`, `FirstRun::new`, `should_show_first_run` | 終了 0、中央値 3.284 ms。内部記録の `completed_ms` は 10/10 回とも 0 ms、完了 stage は `done`。実測出力は 8 件の timeline を表示。ピア不在なので `LocalFallback` 経路。haiku は固定 4 件からの抽出で、実推論ではない |
| 2 回目以降の準備完了表示 | `rope` (以前の初回体験が `Done`) | `should_show_first_run`, `Stage::Done` | 1 回測定で終了 0、約 3 ms。`rope pair` / `rope run MODEL` / `rope earn` の 3 案内だけを表示 |
| 暗黙の初期化・鍵生成 | 任意の `rope` 実行開始時 | `core::config::init`, `is_initialized`, `generate_keypair`, `load_public_key`, `compute_fingerprint` | `$HOME/.rope` に `config.json`, `identity.key`, `identity.pub`, `sessions/`, `logs/` を作成。Ed25519 鍵生成は本物。Unix では秘密鍵を 0600 で作成 |
| ピア発見準備 | `rope pair [--accept MODE]` | `run_pair`, `PairManager`, `AcceptMode`, `generate_verify_code`, `format_pair` | 終了 0、中央値 3.037 ms。6 桁確認コードと統計を表示し、セッションを `Waiting` で保存。実 mDNS / Bluetooth / QR スキャンは行わない |
| ピア受付モード設定 | `rope pair --accept open` 等 | `AcceptMode::Open`, `AcceptMode::LanOnly`, `AcceptMode::ContactsOnly`, `AcceptMode::Off` | 有効値は `open` / `lan-only` / `contacts-only` / `off`、既定 `lan-only`。`off` でも実測では `Waiting` セッションと確認コードが作られた (終了 0)。不正値は終了 1 で `不明な accept モード` |
| Intent 構築と実行計画表示 | `rope run [MODEL] [-p PROMPT] [--privacy MODE] [--verification LEVEL]` | `run_inference`, `Intent::new`, `submit`, `resolve`, `format_plan` | 終了 0、既定では中央値 3.382 ms。計画 (`ExecutionPlan`) まで。実 GPU 推論・ネットワーク送信は行わない |
| 既定 run の安全性ゲート | `rope run` | `Privacy::ConfidentialCompute`, `VerificationLevel::None`, `check_feasibility` | 実測では 3 step、推定 $0.0010、`実行不可`。「TEE 必須なのに検証なし」のため infeasible。これは安全側の既定動作 |
| 明示 run の計画生成 | 例: `rope run mistral-7b -p 'Say hello' --privacy any --verification attested` | `Workload::Inference`, `ProviderChoice::SpotMarket`, `Optimization::PrefixCaching` | 終了 0、中央値 3.225 ms。実測では 4 step、推定 $0.0200、infeasible 表示なし。ただし計画が feasible でも実行は未配線 |
| GPU 貸出準備 | `rope earn [--max-minutes N]` | `run_earn`, `Limits`, `Session::new`, `transition`, `SessionState::Waiting` | 終了 0、中央値 2.942 ms。既定 120 分。`Waiting` セッションと 6 桁確認コードを作る。実貸出ループ・mDNS リスナ・Noise 受信は未配線 |
| 孤児セッション掃除 | `rope pair` / `rope earn` の開始時 | `prune_stale` | `Waiting` / `Idle` / `Stopped` / `Error` または破損 JSON を削除し、`Connecting` / `Verifying` / `Running` だけ保持。実 I/O が無い現状では、連続した `pair`/`earn` の古い `Waiting` が残りにくい |
| プロセス間ロック | `rope pair` / `rope run` / `rope earn` | `LockGuard::acquire`, `acquire_lock_gracefully` | ロック競合時は終了 0 の案内に変える設計。`pair`/`earn` は `pair` ロック、`run` は `intent` ロック |
| ヘルプと版表示 | `rope --help`, `rope <verb> --help`, `rope --version` | `Cli`, `Verb`, `Parser` | `--version` は `rope 0.2.14`。help の run 説明には「省略時は対話的に入力」とあるが、実装は固定既定プロンプトを使い、対話入力はしない (コード確認) |
| CLI 引数エラー | 不正なサブコマンド・不正な数値 | `Cli::try_parse_from` (テスト), clap 生成コード | 未知サブコマンドや `u32` 範囲外は clap により終了 2。`accept`/`privacy`/`verification` の不明値は Rope 側で終了 1 (実測) |

### 1.2 ライブラリ / core state machine として公開される機能

入口は `rope::core` (`src/lib.rs`)。実行例は `examples/library_usage.rs`
(`cargo run --example library_usage` で pair と confidential の状態機械例が正常終了することを確認済)。
CLI から届かない予約 API もここに含める。いずれも pure state machine であり、実ソケット・実 GPU ではない。

| 機能群 | 到達方法 | 識別子 (実在確認済) | 状態 / 備考 |
|---|---|---|---|
| 設定・識別子・フィンガープリント | `use rope::core::config` | `Config`, `NodeConfig`, `SecurityConfig`, `DefaultLimits`, `NetworkMode`, `config_dir`, `config_path`, `save_config`, `format_config` | JSON 設定と Ed25519 公開鍵 fingerprint を管理。`format_config` に対応する CLI 動詞はない |
| 破損復旧つき永続化 | `use rope::core::config` | `atomic_write`, `load_or_recover`, `private_key_path`, `public_key_path`, `session_dir`, `log_dir` | 書込みは一時ファイルから rename。破損 JSON は退避して初期状態へ戻す。WAL ではない |
| ピア発見レコード | `PairManager` | `record_discovery`, `DiscoveredPeer`, `DiscoveryMethod`, `PeerCapabilities` | mDNS / Bluetooth / DHT / Direct を enum で表現。実発見器は未配線。空 pubkey・空表示名を拒否 |
| Noise 握手状態機械 | `PairManager` | `begin_handshake`, `advance_handshake`, `complete_handshake`, `fail_handshake`, `HandshakeSession`, `NoisePattern`, `HandshakeState` | XX/IK/NN の状態遷移のみ。x25519 鍵交換と AEAD は未実装。`advance_handshake` 3 回で `Established` になる例は `library_usage` で確認済 |
| 信頼ストアとピア管理 | `PairManager` | `TrustedIdentity`, `TrustLevel`, `unpair`, `mark_trusted`, `recommend_for_job` | TOFU・明示信頼・能力/評判による推薦を状態として保持。実接続管理は未配線 |
| QR ペアリング token | `PairManager` | `create_pairing_token`, `accept_pairing_token`, `PairingToken::decode`, `verify_hmac`, `is_expired` | blake3 keyed-hash、定数時間比較、nonce リプレイ防止、期限切れ検査は本物。QR 画像の生成/スキャン UI はない |
| 組込みチャレンジコーパス | `ChallengeCorpus` | `ChallengeCorpus::built_in`, `for_model`, `challenge_for_peer`, `BenchmarkEntry` | 5 モデル分の blake3 participation チャレンジ。liveness 用で、正しい LLM 推論の証明ではない |
| proof-of-capability / PoW | `PairManager` | `CapabilityChallenge`, `ChallengeState`, `issue_capability_challenge`, `issue_pow_challenge`, `verify_capability_proof`, `compute_pow_answer` | nonce と peer pubkey に束縛した逐次 blake3。実ピアへ出す経路は未配線 |
| 評判・信頼の更新 | `PairManager` | `reputation_score`, `is_capability_proven_or_trusted`, `is_capability_fresh`, `record_job_outcome` | 成功 3 回で `Unknown` から `Familiar` へ上がる。ジョブ完了イベントの呼び出し元は未配線 |
| pair 永続化・表示 | `rope::core::pair` | `pair_path`, `load_pair`, `save_pair`, `format_pair`, `prune_stale_discoveries`, `prune_completed_challenges` | `format_pair` は `rope pair` 内で表示される。QR/TOFU の詳細統計を見る独立した status 動詞はない |
| TEE インスタンスと attestation モデル | `ConfidentialManager` | `create_tee_instance`, `perform_attestation`, `TeeInstance`, `TeeType`, `TeeStatus`, `AttestationStatus` | H100/H200/Blackwell 等の名前とポリシーで判定するローカルモデル。NVIDIA NRAS/RIM/OCSP の実検証ではない |
| TEE 鮮度管理 | `ConfidentialManager` | `refresh_expired_attestations`, `verified_tee_count`, `freshest_verified_instance`, `active_tee_count`, `update_stats` | `attestation_interval_seconds` 内かを見る。実ハードウェア問い合わせはない |
| セキュアセッション model | `ConfidentialManager` | `create_secure_session`, `SecureSession`, `SessionStatus`, `EncryptionAlgorithm` | attestation 済みかつ鮮度内のみ作成。状態は `Establishing` で作られ、`Active` へ進める経路は未実装 |
| confidential 永続化・表示 | `rope::core::confidential` | `confidential_path`, `load_confidential`, `save_confidential`, `format_confidential` | 初回体験のローカル fallback では保存されるが TEE インスタンスは通常増えない。`format_confidential` を出す CLI 動詞はない |
| Intent 宣言 | `Intent` / `Workload` | `Intent::new`, `with_budget`, `with_latency_ms`, `with_privacy`, `with_verification`, `with_region`, `with_energy` | inference/train/retrieve/batch/agent を宣言できる。CLI が直接使うのは inference のみ |
| workload 分類 | `Workload` | `complexity_class`, `ComplexityClass`, `TrainingMethod` | token 数・件数・step 数から Small/Medium/Large を計算する純粋ロジック |
| Intent 解決・計画 | `IntentManager` | `submit`, `resolve`, `complete`, `ExecutionPlan`, `PlanStep`, `ProviderChoice`, `Optimization` | provider cascade、プライバシー、エネルギー選好、予算、latency、verification を反映した計画を作る。実行はしない |
| Intent 永続化・表示 | `rope::core::intent` | `intent_path`, `load_intent`, `save_intent`, `format_plan` | `rope run` が JSON に保存。`format_plan` 全体を独立表示する CLI 動詞はない |
| セッション状態機械 | `Session` | `Session::new`, `transition`, `generate_verify_code`, `save`, `load`, `delete`, `SessionState` | `Idle → Waiting → Connecting → Verifying → Running → Stopped`、任意状態から `Error`/`Stopped`。`pair`/`earn` は `Waiting` まで |
| Capability token | `Capability` | `sign`, `verify_signature`, `is_expired`, `authorizes`, `validate` | Ed25519 署名・厳密検証は本物。期限と VRAM/時間上限を合成判定。発行・提示の実通信は未配線 |
| セッション管理・緊急停止 | `rope::core::session` | `SessionManager`, `panic_stop`, `is_stop_requested`, `reset_stop_flag`, `get_status`, `cleanup` | `panic_stop` は docker コンテナ名 `rope-` とセッションファイルを best-effort で掃除する設計だが、signal handler 等から未配線 |
| セッション一覧・表示 | `rope::core::session` | `list_sessions`, `format_session`, `format_session_list` | ライブラリ利用は可能。`rope status` 相当の CLI 動詞はない |
| 初回体験オーケストレーション | `FirstRunOrchestrator` | `step_identity`, `step_discovery_start`, `step_discovery_complete`, `step_attest`, `step_build_intent`, `step_demo_completed`, `step_finale`, `step_done`, `abort` | 9 つの `Stage` と中断 `Aborted` を持つ。無人で進む。実ピア発見ではなく既存 `pair.paired` を見る |
| 初回体験の永続化・表示 | `rope::core::first_run` | `first_run_path`, `load_first_run`, `save_first_run`, `format_welcome_letter`, `sample_haiku_response` | `first_run.json` が `Done` なら 2 回目はデモを省略。haiku は固定候補からの決定的選択 |
| 共通短縮表示 | `rope::core` | `short` | UTF-8 境界を壊さず先頭 n 文字を返す共通ユーティリティ |

---

## 2. 核の流れ — 最初の成功まで

### 2.1 現在実際に到達できる「最初の成功」(ローカルデモ完了)

| 操作 | ユーザー操作数 | コード上の入口 / 識別子 | 結果 |
|---|---:|---|---|
| 1. 初回 `rope` を実行 | 1 | `run` → `run_first_run` | 初期化とデモが始まる。追加入力なし |
| 2. 鍵準備 | 0 | `step_identity` | `Welcome → IdentityReady` |
| 3. 発見開始 | 0 | `step_discovery_start` | `IdentityReady → Discovering` |
| 4. 発見完了/ fallback | 0 | `step_discovery_complete` | 実測環境では `paired` が空なので `LocalFallback`、`Discovering → Paired` |
| 5. TEE 判定 | 0 | `step_attest` | ローカル fallback のため attestation skip、`Paired → AttestVerified` |
| 6. Intent 構築 | 0 | `step_build_intent` | `AttestVerified → DemoIntentCreated`。既定モデルと prompt から `Workload::Inference` |
| 7. デモ完了表示 | 0 | `sample_haiku_response` → `step_demo_completed` | 固定 4 件から 1 件選び、`DemoIntentCreated → DemoCompleted` |
| 8. finale/done | 0 | `step_finale` → `step_done` → `format_welcome_letter` | `Finale → Done`。welcome letter を表示し永続化 |

実測値:

- ユーザーが打つコマンド: **1**、追加入力: **0**。
- `FirstRunOrchestrator` の成功ステップ: **8** (`first_run.json` の `stages_completed` も 8)。
- プロセス時間中央値: **3.284 ms** (10 回、最小 3.140 ms、最大 3.708 ms)。
- `first_run.json` 内の `completed_ms`: **0 ms** (10/10 回)。画面表示も `所要時間: 0秒`。
- 終了コード: **0** (10/10 回)。

設計上の値との書き分け: `FirstRunConfig.wow_target_seconds` は **60 秒**だが、
これは目標値でありタイマーではない。実際のローカルデモは数 ms で終わる。
mDNS/Bluetooth/QR の timeout 設定は存在するが、実スキャンが未配線なので現行 CLI の
待ち時間には効いていない (コード確認)。

### 2.2 他動詞の最初の「準備成功」

| 動詞 | ユーザー操作数 | 内部で確認できる流れ | 実測 |
|---|---:|---|---|
| `rope pair` | 1 | `LockGuard::acquire` → `load_pair` → accept mode 更新 → `prune_stale` → `Session::new` → `transition(Waiting)` → `generate_verify_code` → `save` → `format_pair` | 中央値 3.037 ms、終了 0。発見数 0 のまま。実ピア検出は未検証というより未到達 |
| `rope run` (既定) | 1 | `Intent::new` → `submit` → `resolve` → 計画表示 | 中央値 3.382 ms、終了 0。3 step、infeasible。実推論なし |
| `rope run ... --privacy any --verification attested` | 1 | 同上 | 中央値 3.225 ms、終了 0。実測例では 4 step、推定 $0.0200。実推論なし |
| `rope earn` | 1 | `LockGuard::acquire` → `load_pair`/`save_pair` → `prune_stale` → `Session::new` → `transition(Waiting)` → `generate_verify_code` → `save` | 中央値 2.942 ms、終了 0。貸出待機状態の作成まで。実貸出なし |

### 2.3 製品名義上の最初の成功 (他人 GPU で推論) は未到達

「他人のアイドル GPU で実際に推論が完了し、結果が返る」までの操作数は
**未確認 / 測定不能**。理由は少なくとも次の実装が無いため:

- 実 mDNS / Bluetooth / DHT / socket (`PairManager` は記録と状態遷移のみ)
- 実 Noise x25519 鍵交換 / AEAD (`HandshakeState` の遷移のみ)
- 実 GPU 推論エンジンと入出力経路 (`ExecutionPlan` の生成まで)
- 実 NVIDIA NRAS/RIM/OCSP attestation 検証 (`unverified-digest:` は署名ではない)

---

## 3. 上限と定数

値は現行コードを直接確認したもの。実行時にランダム/環境依存で変わるものは
「既定」「範囲」「実測」を分けて書く。

### 3.1 CLI 入力と表示

| 項目 | 値 | 根拠 / 備考 |
|---|---|---|
| CLI 動詞 | 無引数 + `pair` + `run` + `earn` の 4 系統 | `Verb` enum。`help` は clap が自動生成 |
| `pair --accept` 既定 | `lan-only` | 有効値 `open`, `lan-only`, `contacts-only`, `off` |
| `run [MODEL]` 既定 | `llama-3.2-1b-instruct` | 空モデル名は `submit` が拒否 |
| `run --prompt` 既定 | `Explain what Rope does in one sentence.` | 実装は対話入力しない |
| `run --privacy` 既定 | `tee-only` | CLI で受け付ける文字列は `any`, `on-device`, `tee-only` |
| `run --verification` 既定 | `none` | 有効値 `none`, `attested`, `zk`, `full` |
| `run` の出力 token 上限 | `max_output_tokens: 256` | `run_inference` 内固定 |
| 初回デモの出力 token 上限 | `max_output_tokens: 30` | `step_build_intent` 内固定 |
| プロンプト token 推定 | 単語数 × 1.3 | `run_inference` では整数 cast、初回デモの `estimate_tokens` では ceil |
| プロンプト表示長 | 60 chars + `…` | `truncate_str(prompt, 60)`。byte ではなく chars |
| `earn --max-minutes` 既定 | 120 分 | `u32`。0 も受理され、実測で終了 0。上限は型の 4,294,967,295 で、超過は clap 終了 2 |
| セッション確認コード | 100000–999999 の 6 桁 | `gen_range(100_000..1_000_000)` |
| fingerprint 表示 | blake3 先頭 4 byte、`XX:XX:XX:XX` (11 chars) | `compute_fingerprint` |

### 3.2 永続化・ロック

| 項目 | 値 | 根拠 / 備考 |
|---|---|---|
| 状態ディレクトリ | `$HOME/.rope` | home が無い環境では current dir へ fallback |
| 主要ファイル | `config.json`, `identity.key`, `identity.pub`, `first_run.json`, `pair.json`, `intent.json`, `confidential.json`, `sessions/<uuid>.json` | 実測で生成確認。セッションファイルはコマンドによっては作られない |
| 秘密鍵権限 | Unix 0600 | `generate_keypair` |
| ロック待機 | 20 回 × 100 ms = 約 2 秒 | `LockGuard::acquire` |
| stale lock 判定 | Linux は `/proc/<pid>` 不在、非 Linux は 120 秒 | OS 依存の実装分岐 |
| 破損 JSON 復旧 | `.corrupt-<timestamp>` へ退避し初期状態 | `load_or_recover` / `load_first_run` |
| 永続化形式 | JSON checkpoint、WAL なし | `atomic_write` は tmp + rename |

### 3.3 first_run

| 項目 | 値 | 備考 |
|---|---|---|
| `wow_target_seconds` | 60 秒 | 目標判定のみ。待機ではない |
| `mdns_timeout_seconds` | 3 秒 | 実スキャン未配線のため現行 CLI 時間には非適用 |
| `bluetooth_timeout_seconds` | 3 秒 | 同上 |
| `fallback_to_qr_seconds` | 6 秒 | 同上 |
| `fallback_to_local_if_no_peer` | `true` | ピアなしでローカル fallback |
| デモモデル | `llama-3.2-1b-instruct` | first_run 内固定 |
| デモプロンプト | `Write a haiku about lending GPUs to strangers.` | first_run 内固定 |
| 固定 haiku 候補 | 4 件 | `sample_haiku_response` は `started_at` nanos で index 決定 |
| stage 数 | 成功系 9 (`Welcome`…`Done`) + `Aborted` | 実測 `stages_completed` は遷移元を記録するため 8 件 |

### 3.4 pair / 信頼 / proof-of-capability

| 項目 | 値 | 備考 |
|---|---|---|
| mDNS 既定 | enabled、service `_rope._tcp.local.` | 実スキャナ未配線 |
| Bluetooth 既定 | disabled | `PairConfig::default` |
| handshake timeout | 10 秒 | 実タイマー結線は未確認 |
| TOFU | 既定許可 | `allow_tofu: true` |
| idle disconnect | 300 秒 | 実切断ループ未配線 |
| auto handshake | 既定 false | `auto_handshake_on_discovery` |
| discovery stale 掃除 | CLI は 60 秒を渡す | `mgr.prune_stale_discoveries(60)` |
| QR TTL | API 引数。推奨値コメントは 60 秒 | 強制 default ではない |
| QR nonce | 有効期限まで保持し再利用拒否 | `seen_qr_nonces` |
| 組込みコーパス | 5 モデル | `llama-3.2-1b` 30s, `llama-3.2-3b` 45s, `phi-3.5-mini` 30s, `gemma-2-2b` 30s, `mistral-7b` 60s |
| 信頼昇格 | 成功 3 回で `Unknown → Familiar` | `record_job_outcome` |
| 評判スコア | 成功数 / (成功数+失敗数)、試行 0 は 0.0 | `reputation_score` |

### 3.5 confidential / TEE モデル

| 項目 | 値 | 備考 |
|---|---|---|
| 既定 TEE type | `NvidiaGpuTee` | `ConfidentialConfig::default` |
| 既定 security level | `Standard` | 同上 |
| attestation interval | 3600 秒 (1 時間) | 鮮度判定と report 有効期限に使用 |
| secure session timeout | 86400 秒 (24 時間) | `create_secure_session` |
| 既定暗号 | `Aes256Gcm` | 実セッション暗号化は未配線 |
| NVIDIA TEE 対応判定語 | `h100`, `h200`, `b100`, `b200`, `gh200`, `blackwell`, `hopper` | GPU 名文字列を小写化して部分一致 |
| attestation 成功条件 | errors なし かつ trust score 50 以上 | ローカル検証モデル |
| security level score | Maximum 100 / High 85 / Standard 60 / Basic 30 | `validate_security_posture` |
| replay anomaly | interval 内 5 回以上で警告 + penalty | `detect_replay_anomaly` |
| evidence 表記 | `unverified-digest:` + blake3 先頭 8 byte (16 hex chars) | 署名ではない。実 NRAS 検証なし |

### 3.6 intent / 推定モデル

| 項目 | 値 | 備考 |
|---|---|---|
| `IntentConfig.default_privacy` | `OnDevicePreferred` | ライブラリ既定。CLI は `tee-only` を明示設定するため異なる |
| `default_budget_usd` | 0.0 | 0 は no cap |
| `default_verification` | `None` | ライブラリ既定 |
| `max_history` | 10,000 件 | `IntentConfig` |
| active intent queue | 最大 50 件 | `MAX_INTENTS`、超過分は先頭から drop |
| 予算必須化しきい値 | 推定コスト > 10.0 USD | 予算未設定なら infeasible |
| inference complexity | total < 2,000 Small、< 32,000 Medium、それ以上 Large | `prompt_tokens_est + max_output_tokens` |
| batch complexity | total < 1,000,000 Medium、それ以上 Large | `num_items * avg_tokens_per_item` |
| train complexity | `target_steps < 1,000` Medium、それ以上 Large | `complexity_class` |
| agent complexity | `expected_turns < 10` Small、それ以外 Medium | 同上 |
| retrieve complexity | 常に Small | 同上 |
| complexity 倍率 | Small 1.0 / Medium 10.0 / Large 100.0 | provider cost/latency 推定 |
| provider latency 推定 | Local 50、Federated 80、Spot 120、Hyperscaler 100 (×倍率) ms | 静的ヒューリスティック |
| provider cost 推定 | Local $0、Federated $0.001、Spot $0.01、Hyperscaler $0.05 (×倍率) | 静的ヒューリスティック |
| energy base | Small 0.01 / Medium 0.5 / Large 10.0 Wh | provider 倍率 Local 0.5 / Federated 0.8 / Spot 1.0 / Hyperscaler 1.2 |
| verification 追加 | Attested 50ms / ZK 500ms / Full 800ms、各 $0.01 | proof 生成 step として計上。実証明ではない |
| speculative decoding | latency p50 < 150 ms で推定時間半減 | `build_inference_steps` |
| semantic cache | Batch で cost factor 0.7 | 同上 |
| ExecutionPlan confidence | 0.85 固定 | `resolve` |
| TEE 安全ゲート | `ConfidentialCompute` + `VerificationLevel::None` は常に infeasible | 実測で既定 `rope run` が該当 |

### 3.7 session / capability

| 項目 | 値 | 備考 |
|---|---|---|
| `Limits::default` | 60 分 / 8192 MB / 80% | CLI `earn` は max time を指定値で上書き |
| `Config` 既定制限 | 60 分 / 8192 MB / 80% | `DefaultLimits` も同値 |
| ネットワーク既定 | `NetworkMode::None` | セキュリティ既定 |
| trusted images only | `true` | セキュリティ既定 |
| max temperature | 85 ℃ | セキュリティ既定。温度監視の実結線は未確認 |
| session 状態 | `Idle`, `Waiting`, `Connecting`, `Verifying`, `Running`, `Stopped`, `Error` | 正常順は `Idle → Waiting → Connecting → Verifying → Running → Stopped` |
| prune 保持状態 | `Connecting`, `Verifying`, `Running` | それ以外と破損 JSON は削除 |
| Capability 署名長 | Ed25519 signature 64 byte | Base64 で格納、`verify_strict` |
| Capability 判定 | 署名有効 ∧ 未失効 ∧ 要求 VRAM/時間が上限内 | `validate` |

---

## 4. 確かめ方

### 4.1 テスト全走と件数

```bash
cargo test --all-targets
```

2026-12-14 の測定では **185 件中 185 件合格、0 件失敗、0 件 ignored**。
内訳は `cargo test --all-targets -- --list` で再集計できる
(`confidential` 30、`config` 15、`first_run` 19、`intent` 37、`pair` 48、
`session` 22、`core::mod` 1、CLI `main.rs` 13)。

### 4.2 CLI 実測をユーザー状態を汚さず再現する

必ず一時 `$HOME` を使う:

```bash
cargo build
tmp="$(mktemp -d)"
HOME="$tmp" USER=maptest target/debug/rope
HOME="$tmp" USER=maptest target/debug/rope pair
HOME="$tmp" USER=maptest target/debug/rope run
HOME="$tmp" USER=maptest target/debug/rope earn
```

初回体験の内部値は次で数え直せる:

```bash
python3 - "$tmp/.rope/first_run.json" <<'PY'
import json, sys
x = json.load(open(sys.argv[1]))
print('stages_completed =', len(x['stages_completed']))
print('completed_ms =', x['completed_ms'])
print('current_stage =', x['current_stage'])
PY
```

### 4.3 CLI 入力域と help の確認

```bash
target/debug/rope --help
target/debug/rope pair --help
target/debug/rope run --help
target/debug/rope earn --help
target/debug/rope --version
```

異常系の確認例:

```bash
HOME="$(mktemp -d)" target/debug/rope pair --accept bad
HOME="$(mktemp -d)" target/debug/rope earn --max-minutes 4294967296
```

前者は Rope 側の終了 1、後者は clap の終了 2を確認できる。

### 4.4 定数と識別子の再確認

```bash
rg -n 'default_value|max_output_tokens|MAX_INTENTS|wow_target_seconds|mdns_timeout_seconds|handshake_timeout_seconds|attestation_interval_seconds|session_timeout_seconds|max_history|require_budget_above_usd|gen_range' src
rg -n 'run_first_run|run_pair|run_inference|run_earn|FirstRunOrchestrator|IntentManager|PairManager|ConfidentialManager|SessionManager|LockGuard|Capability' src examples
```

### 4.5 ライブラリ入口の確認

```bash
cargo run --example library_usage
```

期待される末尾は `全例が正常終了`。この例は実ネットワークではなく、
`PairManager` と `ConfidentialManager` の状態機械だけを通す。

### 4.6 この地図の未確認項目

- 実ピア発見、実 Noise 鍵交換、実 GPU 推論、実 TEE attestation: **未実装のため未確認**。
- 実ハードウェアでの温度監視・GPU 使用率制御: コード上の制限値はあるが、実効は **未確認**。
- 実ネットワーク越しの NAT traversal / LAN 外接続: **未実装のため未確認**。
- タイムアウト設定 (mDNS 3s、Bluetooth 3s、QR fallback 6s、handshake 10s、idle 300s) が実 I/O 時間に与える効果: 実スキャナ/タイマー未配線のため **未確認**。
