//! What the user has asked for, in each language: whether they spoke of her
//! voice, or asked her to remember something. A page can want such things as
//! well, so the program looks for the words of the user before it does them.
use Topic::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Topic {
    /// Another model or effort.
    Mind,
    /// How she answers.
    Replies,
    /// Her voice, her humour and her language.
    Manner,
    Remember,
    Forget,
    /// One more of something, and not the one that is there.
    Another,
    /// What is on the other screens as well.
    Screens,
}

/// Hindi and Punjabi: a part of the words is enough. Vowel signs with a dot
/// below are written without it here.
const PARTS: &[(Topic, &[&str])] = &[
    (Mind, &["मॉडल", "माडल", "सोच", "दिमाग", "एआई", "तेज", "धीरे", "होशियार", "स्मार्ट", "बेहतर", "एफर्ट", "ਮਾਡਲ", "ਸੋਚ", "ਦਿਮਾਗ", "ਏਆਈ", "ਤੇਜ", "ਹੌਲੀ", "ਹੁਸ਼ਿਆਰ", "ਹੁਸਿਆਰ", "ਸਮਾਰਟ", "ਬਿਹਤਰ"]),
    (Replies, &["आवाज", "बोल", "लिख", "जवाब", "टेक्स्ट", "चुप", "सुना", "पढ़", "पढ", "ਆਵਾਜ", "ਅਵਾਜ", "ਬੋਲ", "ਲਿਖ", "ਜਵਾਬ", "ਟੈਕਸਟ", "ਚੁੱਪ", "ਸੁਣਾ", "ਪੜ"]),
    (Manner, &["आवाज", "बोल", "बात कर", "जार्विस", "हेनरी", "जारविस", "ऑटम", "मजाक", "मजेदार", "मजाकिया", "गंभीर", "प्रोफेशनल", "तंज", "ताने", "अंदाज", "स्टाइल", "मूड", "भाषा", "हिंदी", "हिन्दी", "अंग्रेजी", "इंग्लिश", "पंजाबी", "स्पेनिश", "फ्रेंच", "मस्त", "पागल",
        "अनहिंज", "अनहिज", "अनहिन्ज", "अनहिंग", "बटलर", "सार्कास", "सारकास", "सरकास", "हाइप", "हाईप", "क्लासिक", "नॉर्मल", "नार्मल", "प्रोफेश्नल", "ह्यूमर", "ह्युमर", "हास्य", "लैंग्वेज", "इंगलिश", "अँग्रेजी", "स्पैनिश", "ओटम", "जर्विस", "वॉइस", "वॉयस", "पर्सनालिटी",
        "ਅਨਹਿੰਜ", "ਅਨਹਿਜ", "ਬਟਲਰ", "ਸਾਰਕਾਸ", "ਸਰਕਾਸ", "ਹਾਈਪ", "ਹਾਇਪ", "ਕਲਾਸਿਕ", "ਨਾਰਮਲ", "ਹਿਊਮਰ", "ਹਿਉਮਰ", "ਹਰੂਮ", "ਲੈਂਗੁਏਜ", "ਆਟਮ", "ਓਟਮ", "ਜਰਵਿਸ", "ਵੌਇਸ",
        "ਆਵਾਜ", "ਅਵਾਜ", "ਬੋਲ", "ਗੱਲ ਕਰ", "ਜਾਰਵਿਸ", "ਹੈਨਰੀ", "ਔਟਮ", "ਮਜਾਕ", "ਮਜੇਦਾਰ", "ਗੰਭੀਰ", "ਪ੍ਰੋਫੈਸ਼ਨਲ", "ਅੰਦਾਜ", "ਸਟਾਈਲ", "ਮੂਡ", "ਭਾਸ਼ਾ", "ਬੋਲੀ", "ਹਿੰਦੀ", "ਅੰਗਰੇਜੀ", "ਇੰਗਲਿਸ਼", "ਪੰਜਾਬੀ", "ਸਪੈਨਿਸ਼", "ਫਰੈਂਚ", "ਪਾਗਲ"]),
    (Remember, &["याद रख", "याद कर", "मत भूल", "भूलना मत", "भूलना नहीं", "नोट कर", "ध्यान रख", "ध्यान में रख", "मेरा नाम", "मुझे बुला", "कहकर बुला", "हमेशा", "कभी मत", "कभी नहीं", "आज से", "अब से", "हर बार", "अगली बार", "जब भी", "जब मैं",
        "ਯਾਦ ਰੱਖ", "ਯਾਦ ਰਖ", "ਯਾਦ ਕਰ", "ਨਾ ਭੁੱਲ", "ਭੁੱਲੀਂ ਨਾ", "ਭੁੱਲਣਾ ਨਹੀਂ", "ਨੋਟ ਕਰ", "ਧਿਆਨ ਰੱਖ", "ਧਿਆਨ ਵਿੱਚ ਰੱਖ", "ਮੇਰਾ ਨਾਂ", "ਮੇਰਾ ਨਾਮ", "ਮੈਨੂੰ ਬੁਲਾ", "ਹਮੇਸ਼ਾ", "ਕਦੇ ਨਾ", "ਕਦੇ ਨਹੀਂ", "ਅੱਜ ਤੋਂ", "ਹੁਣ ਤੋਂ", "ਹਰ ਵਾਰ", "ਅਗਲੀ ਵਾਰ", "ਜਦੋਂ ਵੀ", "ਜਦੋਂ ਮੈਂ"]),
    (Forget, &["भूल जा", "भुला", "हटा", "मिटा", "डिलीट", "ਭੁੱਲ ਜਾ", "ਭੁਲਾ", "ਹਟਾ", "ਮਿਟਾ", "ਡਿਲੀਟ"]),
    (Another, &["नया", "नई", "नए", "दूसर", "एक और", "दो विंडो", "दो टैब", "दो बार", "दोनों", "ਨਵਾਂ", "ਨਵੀਂ", "ਨਵੇਂ", "ਦੂਜ", "ਦੂਸਰ", "ਇੱਕ ਹੋਰ", "ਦੋ ਵਿੰਡੋ", "ਦੋ ਟੈਬ", "ਦੋ ਵਾਰ", "ਦੋਵੇਂ", "ਦੋਨੋਂ", "ਦੋਨਾਂ"]),
    (Screens, &["स्क्रीन", "सक्रीन", "मॉनिटर", "मोनिटर", "मानिटर", "डिस्प्ले", "ਸਕ੍ਰੀਨ", "ਸਕਰੀਨ", "ਮਾਨੀਟਰ", "ਮਾਨਿਟਰ", "ਮੌਨੀਟਰ", "ਮੌਨਿਟਰ", "ਡਿਸਪਲੇ"]),
];

/// Spanish and French: words that begin like this, or with a space several.
const STARTS: &[(Topic, &[&str])] = &[
    (Mind, &["modelo", "modèle", "piensa", "pensar", "pienses", "piense", "esfuerzo", "inteligente", "listo", "rápid", "lento", "mejor", "réfléchi", "pense", "effort", "intelligent", "rapide", "lent", "meilleur", "ia"]),
    (Replies, &["voz", "texto", "habl", "escrib", "respond", "respuesta", "contest", "silencio", "call", "lee", "ambos", "voix", "texte", "parl", "écri", "répon", "réponse", "silence", "tais", "lis", "lire", "deux"]),
    (Manner, &["voz", "habl", "jarvis", "henry", "autumn", "mayordomo", "clásic", "normal", "gracios", "divertid", "chist", "broma", "serio", "seria", "profesional", "sarcástic", "sarcasmo", "humor", "tono", "estilo", "idioma", "hindi", "inglés", "español", "francés", "panyabí", "punjabi", "loc",
        "majordome", "classique", "voix", "parl", "drôle", "blague", "sérieu", "professionnel", "sarcas", "humour", "ton", "style", "langue", "anglais", "espagnol", "français", "pendjabi", "fou", "folle"]),
    (Remember, &["recuerda", "acuérdate", "no olvides", "no te olvides", "ten en cuenta", "toma nota", "apunta", "anota", "llámame", "me llamo", "mi nombre", "a partir de ahora", "desde ahora", "siempre", "nunca", "cada vez", "cuando diga", "la próxima vez",
        "souviens", "rappelle toi", "n'oublie", "retiens", "note que", "prends note", "appelle moi", "je m'appelle", "mon nom", "mon prénom", "à partir de maintenant", "désormais", "dorénavant", "toujours", "jamais", "chaque fois", "quand je dis", "la prochaine fois"]),
    (Forget, &["olvida", "borra", "elimina", "quita", "oublie", "efface", "supprime", "enlève"]),
    (Another, &["nuevo", "nueva", "otro", "otra", "segund", "dos", "nouveau", "nouvel", "autre", "deuxième", "second", "deux"]),
    (Screens, &["pantalla", "monitor", "écran", "ecran", "moniteur"]),
];

/// "Yes", "do it" and the like in all languages: one of these, and beside them
/// only what may stand there.
const YES: &str = "yes yeah yep yup sure ok okay absolutely definitely exactly हाँ हां यस येस बिल्कुल बिलकुल जरूर ठीक ओके पक्का करो कीजिए ਹਾਂ ਹਾਂਜੀ ਯੈੱਸ ਯੈਸ ਯੇਸ ਬਿਲਕੁਲ ਜਰੂਰ ਠੀਕ ਓਕੇ ਪੱਕਾ ਕਰੋ sí claro vale dale hazlo seguro perfecto adelante oui ouais ouaip volontiers parfait vas-y allez-y d'accord";
const BESIDE: &str = "please do it go ahead that that's right of course so जी हा कर दो दे दीजिए दीजिये लो है हो जाए सही अच्छा प्लीज वही भाई यार ना अब ਜੀ ਕਰ ਦੇ ਦੋ ਦਿਓ ਦਿਉ ਲਾ ਲਓ ਹੈ ਸਹੀ ਚੰਗਾ ਪਲੀਜ ਯਾਰ ਹੁਣ por favor que supuesto está bien eso bueno de acuerdo si s'il te vous plaît plait bien sûr fais le faites je veux c'est ça ok";

/// What the dots below mean is left out: "ज़" and "ज" are the same here.
pub fn bare(text: &str) -> String {
    let whole = |c| match c {
        '\u{958}' => '\u{915}',
        '\u{959}' => '\u{916}',
        '\u{95A}' => '\u{917}',
        '\u{95B}' => '\u{91C}',
        '\u{95C}' => '\u{921}',
        '\u{95D}' => '\u{922}',
        '\u{95E}' => '\u{92B}',
        '\u{A33}' => '\u{A32}',
        '\u{A36}' => '\u{A38}',
        '\u{A59}' => '\u{A16}',
        '\u{A5A}' => '\u{A17}',
        '\u{A5B}' => '\u{A1C}',
        '\u{A5E}' => '\u{A2B}',
        '\u{2019}' => '\'',
        '-' => ' ',
        c => c,
    };
    text.to_lowercase().chars().filter(|c| !matches!(c, '\u{93C}' | '\u{A3C}' | '\u{200C}' | '\u{200D}')).map(whole).collect()
}

/// "Yes", "बिल्कुल कर दो" or "vas-y", and nothing else.
pub fn agrees(text: &str) -> bool {
    let all = tokens(text);
    let is = |list: &str, w: &str| list.split(' ').any(|o| bare(o) == w);
    // "vas-y" and "allez-y" have become two words.
    let yes = |i: usize| is(YES, &all[i]) || i + 1 < all.len() && is(YES, &format!("{} {}", all[i], all[i + 1])) || i > 0 && is(YES, &format!("{} {}", all[i - 1], all[i]));
    all.len() < 7 && (0..all.len()).any(yes) && (0..all.len()).all(|i| yes(i) || is(BESIDE, &all[i]))
}

/// The words in small letters, without marks and without the dots of `bare`.
pub fn tokens(text: &str) -> Vec<String> {
    let text = bare(text);
    text.split(|c: char| c.is_whitespace() || ",.;:!?\u{BF}\u{A1}\u{964}\"\u{AB}\u{BB}\u{201C}\u{201D}()\u{2026}".contains(c)).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// True if the user has spoken of this in one of the other languages.
pub fn about(said: &str, topic: Topic) -> bool {
    let said = format!(" {} ", tokens(said).join(" "));
    let of = |all: &'static [(Topic, &'static [&'static str])]| all.iter().filter(move |(t, _)| *t == topic).flat_map(|(_, w)| w.iter());
    of(PARTS).any(|w| said.contains(&format!(" {}", bare(w)))) || super::current() != super::Tongue::English && of(STARTS).any(|w| said.contains(&format!(" {w}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_asked_for() {
        let _alone = crate::person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for (said, topic) in [
            ("आज से मुझे बॉस बुलाओ", Remember), ("याद रखना कि मेरी बहन का नाम आना है", Remember), ("वो भूल जाओ", Forget), ("थोड़ा मज़ाकिया बनो", Manner), ("थोड़ा मजाकिया बनो", Manner), ("अंग्रेज़ी में बोलो", Manner),
            ("अब लिखकर जवाब दो", Replies), ("एक नया टैब खोलो", Another), ("ज़्यादा सोचो", Mind), ("ਯਾਦ ਰੱਖੀਂ ਮੇਰਾ ਨਾਂ ਰਾਜ ਹੈ", Remember), ("ਹਿੰਦੀ ਵਿੱਚ ਬੋਲੋ", Manner), ("ਇਹ ਭੁੱਲ ਜਾਓ", Forget),
        ] {
            assert!(about(said, topic), "{said} {topic:?}");
        }
        for (said, topic) in [("यह पेज पढ़ो", Remember), ("मौसम कैसा है", Manner), ("ਮੌਸਮ ਕਿਵੇਂ ਹੈ", Forget), ("open a new tab", Another), ("क्रोम खोल दो", Another), ("मेरे दोस्त को दिखाओ", Another), ("ਕ੍ਰੋਮ ਖੋਲ੍ਹ ਦੋ", Another), ("la voz", Manner)] {
            assert!(!about(said, topic), "{said} {topic:?}");
        }
    }

    #[test]
    fn knows_a_yes_in_every_language() {
        for t in ["Yes", "yeah, do it", "Okay, go ahead", "हाँ", "बिल्कुल कर दो", "हाँ जी, कर दो", "ठीक है", "ਹਾਂ ਜੀ", "ਹਾਂ, ਕਰ ਦਿਓ", "Sí, por favor", "claro que sí", "vale", "Oui, vas-y", "d'accord", "Bien sûr, oui"] {
            assert!(agrees(t), "{t}");
        }
        for t in ["", "do it", "no", "Yes, but not now", "नहीं", "मत करो", "हाँ लेकिन अभी नहीं", "ਨਹੀਂ", "sí, pero mañana", "oui mais pas ça", "यह पेज पढ़ो", "ਠੀਕ ਨਹੀਂ ਹੈ", "open Paint"] {
            assert!(!agrees(t), "{t}");
        }
    }
}
