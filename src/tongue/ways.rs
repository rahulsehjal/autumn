//! How people tell her to talk in another way: in each language, or with English
//! words in other letters. The lists of `phrases` know whole sentences. This
//! knows the words, in whatever order they come, and nothing else may be said
//! with them.
use super::Tongue;
use super::hints::{bare, tokens};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Tongue,
    Person,
    /// Nobody says these about anything else.
    Mood,
    /// These, they do.
    Plain,
}

/// The short order in English that each name stands for, and the one that it is
/// without a verb.
const NAMES: &[(Kind, &str, &str, &str)] = &[
    (Kind::Tongue, "Speak English", "English please", "english इंग्लिश इंगलिश इंग्लिस इंग्लिस् अंग्रेजी अँग्रेजी अंगरेजी अंग्रेज़ी ਅੰਗਰੇਜੀ ਅੰਗ੍ਰੇਜੀ ਇੰਗਲਿਸ਼ ਇੰਗਲਿਸ ਇੰਗਲੀਸ਼ inglés ingles anglais"),
    (Kind::Tongue, "Speak Hindi", "Hindi please", "hindi हिंदी हिन्दी हिंदि ਹਿੰਦੀ ਹਿੰਦੀ hindí"),
    (Kind::Tongue, "Speak Punjabi", "Punjabi please", "punjabi panjabi पंजाबी पञ्जाबी ਪੰਜਾਬੀ panyabí punyabí punyabi pendjabi penjabi"),
    (Kind::Tongue, "Speak Spanish", "Spanish please", "spanish स्पेनिश स्पैनिश स्पानिश ਸਪੈਨਿਸ਼ ਸਪੇਨਿਸ਼ ਸਪੈਨਿਸ español espanol castellano espagnol"),
    (Kind::Tongue, "Speak French", "French please", "french फ्रेंच फ्रैंच फ्रेन्च ਫਰੈਂਚ ਫ੍ਰੈਂਚ ਫਰੇਂਚ ਫ੍ਰੇਂਚ francés frances français francais"),
    (Kind::Person, "Switch to Jarvis", "", "jarvis henry हेनरी हैनरी हेनरि ਹੈਨਰੀ ਹੇਨਰੀ जार्विस जारविस जर्विस जाविस जार्वीस ਜਾਰਵਿਸ ਜਰਵਿਸ ਜਾਰਵੀਸ"),
    (Kind::Person, "Switch to Autumn", "", "autumn ऑटम ओटम आटम ऑटॉम ऑटोम ਔਟਮ ਆਟਮ ਓਟਮ"),
    (Kind::Mood, "Be unhinged", "Unhinged please", "unhinged अनहिंज्ड अनहिंजड अनहिंज अनहिज अनहिज्ड अनहिन्ज्ड अनहिन्ज अनहिंग्ड ਅਨਹਿੰਜਡ ਅਨਹਿੰਜ੍ਡ ਅਨਹਿੰਜ ਅਨਹਿਜ"),
    (Kind::Mood, "Be a butler", "Butler please", "butler बटलर बट्लर ਬਟਲਰ mayordomo majordome"),
    (Kind::Mood, "Be sarcastic", "Sarcastic please", "sarcastic सार्कास्टिक सारकास्टिक सरकास्टिक सार्कैस्टिक सर्कास्टिक ਸਾਰਕਾਸਟਿਕ ਸਰਕਾਸਟਿਕ ਸਾਰਕੈਸਟਿਕ sarcástico sarcástica sarcastique"),
    (Kind::Mood, "Go into hype mode", "Hype please", "hype हाइप हाईप ਹਾਈਪ ਹਾਇਪ"),
    (Kind::Plain, "Be professional", "Professional please", "professional प्रोफेशनल प्रोफेश्नल प्रोफ़ेशनल ਪ੍ਰੋਫੈਸ਼ਨਲ ਪ੍ਰੋਫੈਸਨਲ ਪ੍ਰੋਫੇਸ਼ਨਲ profesional professionnel professionnelle"),
    (Kind::Plain, "Be normal", "Back to normal", "normal classic नॉर्मल नार्मल नॉरमल क्लासिक सामान्य ਨਾਰਮਲ ਨੌਰਮਲ ਕਲਾਸਿਕ normale clásico clásica classique"),
];

/// With one of these, it is about how she speaks.
const SPEAK: &str = "speak talk बोलो बोल बोलना बोलिए बोलिये बोलें बोलती बोलते बात स्पीक टॉक ਬੋਲ ਬੋਲੋ ਬੋਲਣਾ ਬੋਲੀਂ ਬੋਲੇ ਗੱਲ ਗੱਲਾਂ ਸਪੀਕ ਟਾਕ habla hablar hablas hables hable háblame hablame parle parler parles parlez";
/// These change something.
const CHANGE: &str = "switch change back चेंज बदलो बदल बदलिए बदलें बदलना स्विच स्विचओवर वापस बैक ਚੇਂਜ ਚੇਂਜ਼ ਬਦਲ ਬਦਲੋ ਬਦਲੀਂ ਸਵਿੱਚ ਸਵਿਚ ਵਾਪਸ ਵਾਪਿਸ ਬੈਕ cambia cambiar cambie cambiate cámbiate vuelve volver vuelva regresa change changer changez passe passer passez repasse reviens revenir retourne remets";
const BE: &str = "be become बनो बन बनिए बनकर बनना बी ਬਣ ਬਣੋ ਬਣਜਾ ਬਣੀਂ sé ser seas sea ponte sois être soyez deviens";
const KEEP: &str = "रखो रख रखिए रहो हो जाओ ਰੱਖ ਰੱਖੋ ਰਹੋ ਹੋ ਜਾਓ";
/// What belongs to her, for each kind.
const LANGUAGE: &str = "language भाषा लैंग्वेज लैंगवेज लेंग्वेज ਭਾਸ਼ਾ ਬੋਲੀ ਲੈਂਗੁਏਜ ਲੈਂਗਵੇਜ idioma lengua langue";
const VOICE: &str = "voice आवाज वॉइस वॉयस वाइस ਆਵਾਜ਼ ਅਵਾਜ਼ ਵੌਇਸ ਵਾਇਸ voz voix";
const TONE: &str = "humour humor mood tone style मूड मोड अंदाज ह्यूमर ह्युमर टोन स्टाइल ਮੂਡ ਮੋਡ ਅੰਦਾਜ਼ ਹਿਊਮਰ ਹਿਉਮਰ ਹਰੂਮ ਟੋਨ ਸਟਾਈਲ modo mode tono ton estilo style";
/// What may stand around all that, and says nothing about anything else.
const AROUND: &str = "to in the a an you your can please okay ok hey now again just i want and yes \
    में मे से पर को का की के कि अब अभी तुम तू आप तुम्हें तुमको आपको मुझे मुझसे मुझको मेरे हमसे साथ अपनी अपना अपने अपन अपनि तुम्हारी तुम्हारा आपकी आपका है हैं हूँ हूं मैं जा जाइए ओके प्लीज कृपया टू टु फिर दोबारा ही भी ठीक अच्छा सकती सकते सकता क्या चाहता चाहती एक बार करो कर करें करिए करिये कीजिए कीजिये करना दो दे दीजिए दीजिये देना लो लेना यार भाई जी हाँ हां वाला वाली वाले सिर्फ केवल आगे सुनो आओ आ \
    इन गो यूज द अ ए कैन यू योर नाउ हे एंड आई वांट सेट मेक \
    ਵਿੱਚ ਵਿਚ ਚ 'ਚ ਨੂੰ ਦਾ ਦੀ ਦੇ ਤੂੰ ਤੁਸੀਂ ਤੁਸੀ ਤੈਨੂੰ ਤੁਹਾਨੂੰ ਮੈਂ ਮੈਨੂੰ ਮੇਰੇ ਨਾਲ ਆਪਣਾ ਆਪਣੀ ਆਪਣੇ ਅਪਣਾ ਅਪਣੀ ਅਪਣੇ ਤੇਰੀ ਤੇਰਾ ਹੁਣ ਹੈ ਹੈਂ ਜਾ ਓਕੇ ਪਲੀਜ਼ ਟੂ ਫਿਰ ਦੁਬਾਰਾ ਜੀ ਕਿ ਕੀ ਚਾਹੁੰਦਾ ਚਾਹੁੰਦੀ ਹਾਂ ਸਕਦੀ ਸਕਦਾ ਸਕਦੇ ਹੀ ਵੀ ਇੱਕ ਵਾਰ ਕਰ ਕਰੋ ਕਰੀਂ ਕਰਨਾ ਦਿਓ ਦਿਉ ਦੋ ਲਾ ਲੈ ਲਓ ਯਾਰ ਠੀਕ ਅੱਛਾ ਚੰਗਾ ਵਾਲਾ ਵਾਲੀ ਵਾਲੇ ਸਿਰਫ਼ \
    ਇਨ ਗੋ ਯੂਜ਼ ਕੈਨ ਯੂ ਯੂਅਰ ਨਾਓ ਹੇ \
    al en el la los tu su de del puedes puede podrías conmigo ahora por favor nuevo otra vez más mas quiero que me solo sólo vale un una como con pon usa ya y sí si \
    au à l la le les ta ton votre tes peux tu vous pouvez pourrais je veux que avec moi maintenant s il te plaît plait nouveau encore plus comme utilise mets d accord et oui des";

/// With only a name and one of these, it can be about nothing else. "Encore un en
/// français" and "अंग्रेज़ी वाला" are about something that there is in this language.
const ALONE: &str = "please now okay ok hey again में मे अब अभी ओके ठीक है अच्छा प्लीज कृपया जी हाँ हां यार भाई फिर दोबारा सिर्फ केवल हे ਵਿੱਚ ਵਿਚ ਚ 'ਚ ਹੁਣ ਓਕੇ ਠੀਕ ਹੈ ਅੱਛਾ ਚੰਗਾ ਪਲੀਜ਼ ਜੀ ਹਾਂ ਯਾਰ ਫਿਰ ਦੁਬਾਰਾ ਸਿਰਫ਼ ਹੇ \
    en al por favor ahora vale sí si solo sólo à l la le maintenant s il te vous plaît plait d accord et oui";
/// "Vuelve a Autumn" and "जार्विस की आवाज़" are about whom she is, but "reviens, Autumn"
/// is only said to her.
const BEFORE: &str = "to टू टु ਟੂ a à de en";
const AFTER: &str = "में मे पर को की का के ਵਿੱਚ ਵਿਚ ਚ 'ਚ ਨੂੰ ਦੀ ਦਾ ਦੇ ਤੇ";

fn is(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|w| bare(w) == word)
}

fn name(word: &str) -> Option<usize> {
    NAMES.iter().position(|n| is(n.3, word))
}

/// The order for each language, voice and humour that is named here.
pub fn named(text: &str) -> Vec<&'static str> {
    tokens(text).iter().filter_map(|w| name(w)).map(|i| NAMES[i].1).collect()
}

/// "अपनी भाषा इंग्लिश में चेंज करो" is "Speak English", and "अंग्रेज़ी में" alone is
/// "English please", which is only clear just after a change.
pub fn order(now: Tongue, text: &str) -> Option<String> {
    let all = tokens(&text.replace(['\'', '\u{2019}'], " "));
    if all.is_empty() || all.len() > 14 {
        return None;
    }
    // What is said in English has rules of its own.
    const ENGLISH: &str = "english hindi punjabi panjabi spanish french jarvis henry autumn unhinged butler sarcastic hype professional normal classic";
    if now == Tongue::English && all.iter().filter(|w| name(w).is_some()).all(|w| is(ENGLISH, w)) {
        return None;
    }
    let mut named: Vec<usize> = all.iter().filter_map(|w| name(w)).collect();
    named.sort_unstable();
    named.dedup();
    // Her name is said to her, if it is not all there is.
    let called = named.len() > 1 && name(&all[0]).is_some_and(|i| NAMES[i].0 == Kind::Person);
    if named.len() > 1 {
        named.retain(|&i| NAMES[i].0 != Kind::Person);
    }
    let [one] = named[..] else { return None };
    let (kind, order, short, _) = NAMES[one];
    let has = |lists: &[&str]| all.iter().any(|w| lists.iter().any(|l| is(l, w)));
    if !all.iter().all(|w| name(w).is_some() || [SPEAK, CHANGE, BE, KEEP, LANGUAGE, VOICE, TONE, AROUND].iter().any(|l| is(l, w))) {
        return None;
    }
    // "Je parle anglais" and "मैं अंग्रेज़ी बोल सकता हूँ" are remarks, and no wishes.
    if has(&["je"]) && !has(&["veux"]) || has(&["सकता सकती ਸਕਦਾ ਸਕਦੀ"]) && has(&["मैं ਮੈਂ"]) && !has(&["में मे ਵਿੱਚ ਵਿਚ ਚ"]) {
        return None;
    }
    let whom = |i: usize| i > 0 && [BEFORE, BE].iter().any(|l| is(l, &all[i - 1])) || all.get(i + 1).is_some_and(|w| [AFTER, BE, VOICE].iter().any(|l| is(l, w)));
    if kind == Kind::Person && !(0..all.len()).any(|i| name(&all[i]) == Some(one) && whom(i)) {
        return None;
    }
    let clear = match kind {
        Kind::Tongue => has(&[SPEAK, CHANGE, LANGUAGE]),
        Kind::Person => has(&[CHANGE, BE, VOICE]),
        Kind::Mood => has(&[SPEAK, CHANGE, BE, KEEP, TONE]),
        // "Modo normal" may be about a game.
        Kind::Plain => has(&[SPEAK, BE]) || all.iter().any(|w| is(TONE, w) && !is("modo mode मोड ਮੋਡ", w)),
    };
    let alone = if kind == Kind::Tongue { all.iter().all(|w| name(w).is_some() || is(ALONE, w)) } else { all.len() < 6 };
    let order = match clear {
        true => order,
        false if short.is_empty() || !alone => return None,
        false => short,
    };
    Some(if called { format!("Autumn, {order}") } else { order.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::{Mood, Person};
    use crate::wish::{self, Wish};

    #[test]
    fn every_order_is_one_that_is_known() {
        let _alone = crate::person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        // The short ones are clear just after a change.
        [Person::Jarvis, Person::Autumn].into_iter().for_each(crate::person::choose);
        for (kind, order, short, _) in NAMES {
            assert!(matches!((kind, wish::heard(order)), (Kind::Tongue, Some(Wish::Tongue(_))) | (Kind::Person, Some(Wish::Person(_))) | (Kind::Mood | Kind::Plain, Some(Wish::Mood(_)))), "{order}");
            assert!(short.is_empty() || wish::is_brief(short) || *short == "Back to normal", "{short}");
        }
    }

    #[test]
    fn knows_the_ways_to_ask_for_another_manner() {
        use Tongue::*;
        let _alone = crate::person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (t, p, m) = (Wish::Tongue, Wish::Person, Wish::Mood);
        for (now, said, wish) in [
            (Hindi, "अपने भाषा इंग्लिश में चेंज कर सकती हो", t(English)),
            (Hindi, "भाषा इंग्लिश में चेंज करो", t(English)),
            (Hindi, "अंग्रेज़ी में बोलो", t(English)),
            (Hindi, "ऑटम, अंग्रेज़ी में बात करो", t(English)),
            (Hindi, "स्विच बैक टू इंग्लिश", t(English)),
            // So the Hindi listener has written down what was said in English.
            (Hindi, "स्विच बैक टू ऑटम", p(Person::Autumn)),
            (Hindi, "अब अंग्रेजी में बोलो", t(English)),
            (Hindi, "स्पीक इंग्लिश प्लीज़", t(English)),
            (Hindi, "अब तुम पंजाबी में बोलो", t(Punjabi)),
            (Hindi, "मैं हिंदी में बात करना चाहता हूँ", t(Hindi)),
            (Hindi, "बैक टू ऑटम", p(Person::Autumn)),
            (Hindi, "जार्विस की आवाज़ में बोलो", p(Person::Jarvis)),
            (Hindi, "वापस ऑटम बन जाओ", p(Person::Autumn)),
            (Spanish, "vuelve a Autumn", p(Person::Autumn)),
            (Hindi, "मैं तुम्हें चाहता हूँ कि तुम अनहिज के रखो", m(Mood::Unhinged)),
            (Hindi, "अपना ह्यूमर बटलर कर दो", m(Mood::Butler)),
            (Hindi, "नॉर्मल बनो", m(Mood::Classic)),
            (Punjabi, "ਤੂੰ ਆਪਣਾ ਹਰੂਮ ਹੈ ਬਟਲਰ ਚ ਚੇਂਜ ਕਰ ਲਾ", m(Mood::Butler)),
            (Punjabi, "ਅੰਗਰੇਜ਼ੀ ਵਿੱਚ ਬੋਲੋ", t(English)),
            (Punjabi, "ਇੰਗਲਿਸ਼ ਚ ਗੱਲ ਕਰੋ", t(English)),
            (Punjabi, "ਸਵਿੱਚ ਟੂ ਜਾਰਵਿਸ", p(Person::Jarvis)),
            (Spanish, "habla ingl\u{E9}s", t(English)),
            (Spanish, "Cambia tu idioma al ingl\u{E9}s, por favor", t(English)),
            (Spanish, "vuelve a hablar en ingl\u{E9}s", t(English)),
            (Spanish, "s\u{E9} un mayordomo", m(Mood::Butler)),
            (French, "parle anglais", t(English)),
            (French, "Repasse \u{E0} l\u{2019}anglais, s\u{2019}il te pla\u{EE}t", t(English)),
            (French, "reviens \u{E0} Autumn", p(Person::Autumn)),
            (French, "sois sarcastique", m(Mood::Sarcastic)),
            // The old ears are still open for a moment.
            (English, "अंग्रेज़ी में बोलो", t(English)),
            (English, "parle fran\u{E7}ais", t(French)),
        ] {
            let got = super::super::heard(now, said);
            let got = if now == English { order(now, said).unwrap_or(got) } else { got };
            let got = crate::attention::called(&got).unwrap_or(got);
            assert_eq!(wish::heard(&got), Some(wish), "{said} -> {got}");
        }
        // This one is about her only while there is a humour to end.
        let back = || wish::heard(&super::super::heard(Hindi, "गो बैक टू नॉर्मल"));
        assert_eq!(back(), None);
        crate::person::choose_mood(Mood::Unhinged);
        assert_eq!(back(), Some(m(Mood::Classic)));
        crate::person::choose_mood(Mood::Classic);
    }

    #[test]
    fn leaves_alone_what_is_about_something_else() {
        for said in [
            "इसे अंग्रेज़ी में लिखो", "फ़िल्म की भाषा हिंदी में चेंज करो", "मैं हिंदी बोलता हूँ", "हिंदी गाने चलाओ", "अंग्रेज़ी मत बोलो", "ऑटम बोलो", "जार्विस", "क्रोम खोलो", "नॉर्मल मूवी चलाओ",
            "अंग्रेज़ी वाला", "मुझे अंग्रेज़ी में दो", "मैं अंग्रेज़ी बोल सकता हूँ", "वापस जाओ ऑटम", "ਵਾਪਸ ਜਾ ਔਟਮ", "vuelve, Autumn", "reviens Autumn", "otra en espa\u{F1}ol", "pon en espa\u{F1}ol", "encore un en fran\u{E7}ais", "mets en fran\u{E7}ais",
            "ਹਿੰਦੀ ਗਾਣੇ ਚਲਾਓ", "ਅੰਗਰੇਜ਼ੀ ਨਾ ਬੋਲੋ", "traduce esto al ingl\u{E9}s", "hablo espa\u{F1}ol y franc\u{E9}s", "Je parle anglais", "traduis en anglais", "change de fen\u{EA}tre", "reviens en arri\u{E8}re", "",
        ] {
            for now in Tongue::ALL {
                assert!(order(now, said).is_none(), "{now:?} {said} {:?}", order(now, said));
            }
        }
        for said in ["speak english", "switch to hindi", "english", "use the butler"] {
            assert_eq!(order(Tongue::English, said), None, "{said}");
        }
        assert_eq!(order(Tongue::Hindi, "अंग्रेज़ी में").as_deref(), Some("English please"));
        assert_eq!(order(Tongue::Hindi, "ठीक है, पंजाबी").as_deref(), Some("Punjabi please"));
        assert_eq!(order(Tongue::French, "En anglais, s\u{2019}il te pla\u{EE}t").as_deref(), Some("English please"));
        assert_eq!(order(Tongue::Spanish, "pon el modo normal").as_deref(), Some("Back to normal"), "only while there is a humour to end");
        assert_eq!(order(Tongue::Punjabi, "ਇੰਗਲਿਸ਼").as_deref(), Some("English please"));
    }
}
