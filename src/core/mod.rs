//! Rope Core — ROPE_2028 6 モジュール構成
//!
//! 状態 (2026-12-02): 122 → 6 モジュール (-95%)
//! 全モジュール配線済 (dead code ゼロ)
//!
//! ## 4 動詞 (main.rs) と core モジュール対応
//!
//! ```text
//! rope            (無引数)  → first_run + pair + confidential + intent
//! rope pair                 → pair
//! rope run <model>          → intent + confidential
//! rope earn                 → pair
//! ```
//!
//! ## 6 モジュールの役割
//!
//! - `config`        — 鍵生成、設定パス、storage 基盤 (27 deps)
//! - `pair`          — mDNS+Noise 発見、TOFU 信頼ストア (10 deps)
//! - `confidential`  — GPU TEE attestation、LANDMINES 2 対応 (2 deps)
//! - `intent`        — Workload/Privacy/Budget の上位抽象 (2 deps)
//! - `session`       — 1:1 GPU 貸借セッション状態 (2 deps)
//! - `first_run`     — 60秒 wow moment オーケストレータ (1 dep)
//!
//! ## 削除されたもの (RETIREMENT_MANIFEST 完了)
//!
//! 「とりあえず後で使うかも」の死蔵在庫を含む 115 モジュールを削除。
//! Apple 流: 約束されてない機能のためにスロットを残さない。
//! 必要になったら lib から import すればよい。

pub mod confidential;
pub mod config;
pub mod first_run;
pub mod intent;
pub mod pair;
pub mod session;

/// 表示用に文字列を先頭 `n` 文字へ安全に切り詰める (UTF-8 境界を割らない)。
///
/// `&s[..n]` のバイトスライスはマルチバイト境界に当たると panic する。
/// ID は通常 ASCII だが、ピア名等に任意文字列が入りうるため共通化して防御する。
pub fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_short_respects_utf8_boundaries() {
        // マルチバイト文字でも panic せず char 単位で切り詰める
        assert_eq!(short("あいうえお", 3), "あいう");
        assert_eq!(short("abcdef", 3), "abc");
        // n が長さ以上なら全体を返す
        assert_eq!(short("ab", 5), "ab");
    }
}
