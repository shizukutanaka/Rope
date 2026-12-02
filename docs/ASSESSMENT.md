# 現段階の評価 — 長所 / 短所 / 改善点

> 更新: 2026-12-02。対象: v0.2.14 + 決済機能削除の未リリース変更。
> 旧版には決済機能 (ecash / escrow / Cashu) を前提にした評価が含まれていたが、
> 製品判断によりそれらは削除された。本版は現在のコードベースだけを評価する。

---

## 長所 (Strengths)

1. **設計の極端な集中** — 4 動詞 (`rope` / `pair` / `run` / `earn`) と
   6 core モジュールだけ。トップレベルの概念数が少なく、コードの責務を追いやすい。
2. **pure state machine と I/O の分離** — `core/` は同期・pure Rust で、状態遷移を
   単体テストできる。実 I/O が未結線である弱点はあるが、その分離自体は正しい。
3. **正直な capability boundary** — CLI・README・SECURITY が「今動くもの」と
   「まだ動かないもの」を分けて開示している。デモを実能力と偽らない文化は維持すべき芯。
4. **品質ゲートが厳しい** — `unsafe_code = deny`、警告の厳格化、`clippy -D warnings`、
   `fmt --check` をローカル基準にしている。
5. **QR ペアリングと capability token には本物の暗号がある** — QR の blake3 keyed-MAC、
   nonce リプレイ防止、Ed25519 署名はプレースホルダではない。
6. **初回体験の状態機械が先に作られている** — 実 P2P/推論が結線されたとき、
   `first_run` はそのままエンドツーエンド体験のテスト骨格になりうる。

---

## 短所 (Weaknesses)

1. **実 P2P I/O が皆無** — mDNS/Bluetooth/DHT/Noise はすべて状態機械のみで、
   ソケットを開かない。実質 LAN ですら実通信できない。
2. **NAT 越えがない** — hole punching / relay / AutoNAT 相当がなく、インターネット越しの
   他人 GPU という製品価値に到達できない。最大の機能的欠落。
3. **推論エンジンが型すら存在しない** — `ExecutionPlan` は作れるが、実行する主体がない。
   これは単なる未配線ではなく、製品の中核能力の空白。
4. **proof-of-execution がない** — `VerificationLevel` は enum だけ。手抜き計算・故障・
   悪意ある出力を区別できない。
5. **TEE attestation がプレースホルダ** — `unverified-digest:` 署名は正直に印付け
   されているが、NRAS/RIM/OCSP を検証しない。プライバシー保証の根拠にはならない。
6. **TEE 供給の矛盾** — プライバシー訴求は Hopper/Blackwell 系を前提にするが、
   「アイドル GPU」の多くを占める消費者 GPUは CC 非対応。ルーティングガードはあるが、
   市場構造の問題は未解決。
7. **CI が未有効化** — `.github/ci.yml.disabled` はあるが GitHub Actions では走らない。
   品質ゲートはローカル依存。
8. **永続化がチェックポイント中心** — 実セッション開始後は、状態遷移ごとの WAL 相当が
   必要になる可能性が高い。

---

## 改善点 (Improvements)

優先順は [`FIRST_PRINCIPLES_AUDIT.md`](FIRST_PRINCIPLES_AUDIT.md) の演繹と一致させる。

1. **実 P2P 結線** — mDNS → Noise → NAT 越え。runbook:
   [`P2P_IMPLEMENTATION_READINESS.md`](P2P_IMPLEMENTATION_READINESS.md)。
2. **推論エンジン統合** — 最初は CPU・ローカルモデル・非 TEE でよい。
   「実際に計算できる」ことが製品の中核。候補比較:
   [`RESEARCH_UPDATE_2026-08.md`](RESEARCH_UPDATE_2026-08.md) §2。
3. **検証エンジン** — 推論実行の後段。Hollow-LLM 攻撃があるため、出力の一致だけでなく
   投入計算量をどう担保するかを設計条件に入れる。
   [`RESEARCH_UPDATE_2026-08.md`](RESEARCH_UPDATE_2026-08.md) §1。
4. **実 TEE attestation 検証** — NVIDIA NRAS/RIM/OCSP チェーン。`confidential` の
   プレースホルダを置き換える。
5. **CI 有効化** — ただし secrets アクセスを伴うため、ユーザーの明示同意なしに
   `.github/workflows/` へ移動しない。
6. **セッション永続化の強化** — 実実行ができた後に、中断耐性の設計と一緒に行う。

---

## 2026-12-02 の製品判断が評価に与える影響

決済機能の削除により、以前の評価にあった以下の論点は現在のコードベースの論点ではない。

- bearer token の暗号的正しさ (BDHKE)
- mint への HTTP 接続
- escrow / streaming payment の状態遷移
- sats ↔ USD 換算や支払いレート
- 支払い履歴を信頼根拠に使う設計

これらは今後の Rope の改善対象ではない。再導入には新たな明示的な製品判断が必要。

一方で、決済を外しても **A1 (発見)・A3 (実行)・A4 (検証)・A5 (秘匿)** の欠落は
残る。決済削除はスコープを明確にしたが、貸し借りの中核能力を完成させたわけではない。

---

## 次の一手 (推奨順)

1. `cargo build && cargo test --all-targets` が通る環境で現状を固定する
2. mDNS だけでも実ソケットで発見できるようにする (最小の A1 slice)
3. ローカルモデルパスを使う CPU 推論の最小 slice を feature-gated で追加する (A3)
4. その 2 つを `first_run` の状態機械に結線し、初めて「シミュレーションではない」
   エンドツーエンドを 1 本通す
5. その後で Noise・NAT・attestation・proof-of-execution を設計する
