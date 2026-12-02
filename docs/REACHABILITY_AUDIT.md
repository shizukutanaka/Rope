# `core/` 到達可能性監査

> 更新: 2026-12-02。決済機能削除後の状態に合わせて再編した。
> 2026-07-06 時点の詳細な関数別監査は `ecash` / `cashu_mint` を含む旧構成を
> 対象にしていたため、現行ツリーの正確な一覧としては使えない。履歴は git に残る。
> 本書は現行構成での到達可能性サマリと、再監査の方法を示す。

---

## 現行構成で到達するもの

| CLI 動詞 | 到達する主な core API | 実 I/O |
|---|---|---|
| `rope` | `first_run` の stage 遷移、`pair`/`confidential` の load/save、demo `Intent` 構築 | なし |
| `rope pair` | `load_pair`/`save_pair`、accept mode 更新、`Session::Waiting` 作成、`format_pair` | なし |
| `rope run` | `Intent::new`、privacy/verification 設定、`IntentManager::submit`/`resolve`、`format_plan` | なし |
| `rope earn` | `load_pair`/`save_pair`、`Session::Waiting` 作成 | なし |

決済機能は「未到達」ではなく、2026-12-02 にコードごと削除された。
`EcashManager`、mint client、escrow、streaming payment への参照は現行 `src/` に残っていない。

---

## 到達しないが意図的に保持しているもの

- `pair::CapabilityChallenge` / proof-of-capability 一式 — 未知ピア信頼 (A2) の
  先行実装。実 P2P 結線時に使う予約 API。
- `confidential` の詳細な attestation/policy API の一部 — 実 NRAS 検証の置換対象。
- `session` capability token / `SessionManager` / panic-stop 関連 — 実実行層の設計時に
  再評価する。呼出ゼロのみを理由に削除しない。
- 一部の `format_*` — 表示する `rope status` 相当の動詞がなく未到達。4 動詞最小主義と
  観測可能性のトレードオフなので、製品判断が必要。

---

## 再監査の方法 (ビルド可能な環境向け)

1. `cargo test --all-targets` を通す。
2. `src/lib.rs` / `src/main.rs` の `#![allow(dead_code)]` は、予約 API を意図的に
   保持するためのものである。削除候補を機械的に dead code 判定しない。
3. 各候補について次を記録する:
   - 4 動詞から到達するか
   - テストから直接呼ばれるか
   - A1-A6 のどの製品公理に対応するか
   - 実 P2P / 推論実行の runbook から参照されているか
4. どの公理にも対応せず、runbook からも参照されず、テストのためだけに存在する関数は
   削除候補とする。
5. 支払い・課金・精算に関係する API が再出現した場合は、それだけで削除対象。
   2026-12-02 の製品判断を覆す明示指示がない限り再導入しない。

---

## 現在の注意点

`#![allow(dead_code)]` 配下で保持されている API は、コンパイラが警告を出さなくても
「到達しない = 削除してよい」ではない。Rope は実 I/O 前の状態機械を先に作る方針のため、
到達可能性は **現行 CLI からの到達** と **製品公理に対する必然性** の両方で判断する。
