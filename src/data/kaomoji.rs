//! Faces made of ordinary characters.

use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kaomoji {
    pub text: Cow<'static, str>,
    pub name: Cow<'static, str>,
}

/// The best known ones first.
const BUILT_IN: [(&str, &str); 63] = [
    (r"¯\_(ツ)_/¯", "shrug, no idea"),
    ("(╯°□°)╯︵ ┻━┻", "flipping a table"),
    ("┬─┬ノ( º _ ºノ)", "putting the table back politely"),
    ("( ͡° ͜ʖ ͡°)", "lenny face, smirk"),
    ("ʕ•ᴥ•ʔ", "bear"),
    ("(=^･ω･^=)", "happy cat"),
    ("ฅ^•ﻌ•^ฅ", "cat paws"),
    ("(ﾉ◕ヮ◕)ﾉ*:･ﾟ✧", "throwing sparkles, magic"),
    ("(づ｡◕‿‿◕｡)づ", "hug"),
    ("(ಠ_ಠ)", "disapproval, serious look"),
    ("(◕‿◕)", "content smile"),
    ("(｡◕‿◕｡)", "sweet smile"),
    ("＼(^o^)／", "hooray, arms up"),
    ("(T_T)", "crying"),
    ("(╥﹏╥)", "sobbing"),
    ("(｡♥‿♥｡)", "heart eyes, in love"),
    ("(⌐■_■)", "cool, sunglasses"),
    ("( ˘ ³˘)♥", "kiss"),
    ("m(_ _)m", "bowing, thank you, sorry"),
    ("(^_^)", "happy"),
    ("(´・ω・`)", "cute, shy"),
    ("(≧◡≦)", "delighted"),
    ("(≧∇≦)", "overjoyed"),
    ("(✿◠‿◠)", "flower girl smile"),
    ("٩(◕‿◕｡)۶", "dancing for joy"),
    ("(¬‿¬)", "sly look, smirk"),
    ("(๑>◡<๑)", "excited, blushing"),
    ("(￣ω￣;)", "awkward, sweating"),
    ("ヾ(＾∇＾)", "cheerful, waving"),
    ("(⊙_⊙)", "staring, stunned"),
    ("ᕙ(⇀‸↼‶)ᕗ", "flexing, strong"),
    ("(=^･ｪ･^=)", "cat face"),
    ("(=｀ω´=)", "grumpy cat"),
    ("(=^-ω-^=)", "sleepy cat"),
    ("(=^‥^=)", "smug cat"),
    ("ฅ(＾・ω・＾ฅ)", "cat reaching with its paws"),
    ("(=①ω①=)", "wide-eyed cat"),
    ("(ΦωΦ)", "cat with big eyes"),
    ("(^・ω・^)", "little cat"),
    ("(=^ ◡ ^=)", "smiling cat"),
    ("ヽ(=^･ω･^=)ﾉ", "cheering cat"),
    ("(=ＴェＴ=)", "crying cat"),
    ("≽^•⩊•^≼", "kitten, purring"),
    ("(ﾐ･｡･ﾐ)♡", "shy cat with a heart"),
    ("=ᗜωᗜ=", "open-mouthed cat"),
    ("(≧ω≦)", "laughing, squinting"),
    ("OwO", "owo, surprised"),
    (">w<", "squeezing eyes shut"),
    ("UwU", "uwu, cute"),
    ("(^_−)☆", "wink with star"),
    ("(≧▽≦)", "laughing"),
    ("ヽ(^o^)ノ", "hooray"),
    ("(♥‿♥)", "in love"),
    ("(づ ̄ ³ ̄)づ", "hug and kiss"),
    ("(^_^)/", "waving hello"),
    ("(；_；)", "sad, tears"),
    ("(>_<)", "ouch, annoyed"),
    ("(¬_¬)", "sceptical side eye"),
    ("(-_-)zzz", "asleep"),
    ("(o_O)", "puzzled"),
    ("(°ロ°)", "shocked"),
    ("┬─┬ノ(ಠ_ಠノ)", "putting the table back"),
    ("(•_•)", "serious stare"),
];

pub fn built_in() -> Vec<Kaomoji> {
    BUILT_IN
        .into_iter()
        .map(|(text, name)| Kaomoji {
            text: text.into(),
            name: name.into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn built_in_ones_are_complete_and_different() {
        let all = built_in();
        let texts: HashSet<_> = all.iter().map(|kaomoji| &kaomoji.text).collect();
        assert_eq!(texts.len(), all.len());
        for Kaomoji { text, name } in &all {
            assert!(!name.is_empty());
            assert_eq!(text.trim(), text);
        }
    }
}
