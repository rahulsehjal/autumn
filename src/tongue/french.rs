//! How French is written and spoken. Kokoro has learned French from a program
//! that writes one stress into every word that has a meaning, before its last
//! vowel, and nasal vowels with a combining tilde. So does this file.
use super::Sound;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Small words, which lean on the next one and have no stress of their own.
const SMALL: &[(&str, &str)] = &[
    ("le", "lə"), ("la", "la"), ("les", "le"), ("un", "œ̃"), ("une", "yn"), ("des", "de"), ("du", "dy"), ("de", "də"), ("au", "o"), ("aux", "o"), ("à", "a"), ("et", "e"), ("ou", "u"),
    ("mais", "mɛ"), ("ni", "ni"), ("car", "kar"), ("je", "ʒə"), ("tu", "ty"), ("il", "il"), ("elle", "ɛl"), ("on", "ɔ̃"), ("nous", "nu"), ("vous", "vu"), ("ils", "il"), ("elles", "ɛl"),
    ("me", "mə"), ("te", "tə"), ("se", "sə"), ("ce", "sə"), ("y", "i"), ("en", "ɑ̃"), ("ne", "nə"), ("que", "kə"), ("qui", "ki"), ("dont", "dɔ̃"), ("mon", "mɔ̃"), ("ton", "tɔ̃"), ("son", "sɔ̃"),
    ("ma", "ma"), ("ta", "ta"), ("sa", "sa"), ("mes", "me"), ("tes", "te"), ("ses", "se"), ("ces", "se"), ("nos", "no"), ("vos", "vo"), ("notre", "nɔtr"), ("votre", "vɔtr"), ("leur", "lœr"),
    ("leurs", "lœr"), ("cet", "sɛt"), ("cette", "sɛt"), ("est", "ɛ"), ("es", "ɛ"), ("a", "a"), ("as", "a"), ("ai", "e"), ("ont", "ɔ̃"), ("sont", "sɔ̃"), ("suis", "sɥi"), ("dans", "dɑ̃"),
    ("sur", "syr"), ("sous", "su"), ("par", "par"), ("pour", "pur"), ("sans", "sɑ̃"), ("avec", "avɛk"), ("chez", "ʃe"), ("si", "si"), ("comme", "kɔm"), ("quand", "kɑ̃"), ("où", "u"),
    // Before an apostrophe.
    ("l", "l"), ("d", "d"), ("j", "ʒ"), ("n", "n"), ("m", "m"), ("t", "t"), ("s", "s"), ("c", "s"), ("ç", "s"), ("qu", "k"),
];

/// Words that do not follow the rules. Their plural is the same.
const WORDS: &[(&str, &str)] = &[
    // Forms of verbs.
    ("eu", "y"), ("eue", "y"), ("eus", "y"), ("eut", "y"), ("eût", "y"), ("eurent", "yr"), ("eues", "y"), ("vont", "vɔ̃"), ("aient", "ɛ"), ("faisons", "fəzɔ̃"), ("faisais", "fəzɛ"),
    ("faisait", "fəzɛ"), ("faisaient", "fəzɛ"), ("faisant", "fəzɑ̃"), ("faisions", "fəzjɔ̃"), ("faisiez", "fəzje"), ("satisfaisant", "satisfəzɑ̃"), ("satisfaisante", "satisfəzɑ̃t"), ("faisable", "fəzabl"),
    ("refaisons", "rəfəzɔ̃"), ("étions", "etjɔ̃"), ("asseoir", "aswar"), ("assieds", "asje"), ("assied", "asje"), ("rassieds", "rasje"), ("serai", "səre"), ("serais", "sərɛ"), ("serait", "sərɛ"), ("sera", "səra"),
    ("seras", "səra"), ("serez", "səre"), ("serons", "sərɔ̃"), ("seront", "sərɔ̃"), ("seraient", "sərɛ"), ("ferai", "fəre"), ("fera", "fəra"), ("feras", "fəra"), ("ferez", "fəre"), ("feront", "fərɔ̃"),
    ("ferons", "fərɔ̃"), ("ferais", "fərɛ"), ("ferait", "fərɛ"), ("convient", "kɔ̃vjɛ̃"), ("scanner", "skanɛr"), ("être", "ɛtr"), ("sens", "sɑ̃s"), ("sent", "sɑ̃"), ("dors", "dɔr"), ("sais", "sɛ"),
    ("haïr", "air"), ("hais", "ɛ"), ("hait", "ɛ"), ("appellera", "apɛlra"), ("appellerai", "apɛlre"), ("envoyez", "ɑ̃vwaje"), ("vis", "vi"), ("vainc", "vɛ̃"),
    // Numbers.
    ("zéro", "zero"), ("deux", "dø"), ("trois", "trwa"), ("quatre", "katr"), ("cinq", "sɛ̃k"), ("six", "sis"), ("sept", "sɛt"), ("huit", "ɥit"), ("neuf", "nœf"), ("dix", "dis"), ("vingt", "vɛ̃"),
    ("cent", "sɑ̃"), ("mille", "mil"), ("deuxième", "døzjɛm"), ("sixième", "sizjɛm"), ("septième", "sɛtjɛm"), ("dixième", "dizjɛm"), ("vingtième", "vɛ̃tjɛm"), ("soixante", "swasɑ̃t"),
    ("soixantaine", "swasɑ̃tɛn"), ("soixantième", "swasɑ̃tjɛm"), ("second", "səɡɔ̃"), ("seconde", "səɡɔ̃d"), ("secondaire", "səɡɔ̃dɛr"), ("secondes", "səɡɔ̃d"), ("vingtaine", "vɛ̃tɛn"),
    // People.
    ("femme", "fam"), ("monsieur", "məsjø"), ("messieurs", "mesjø"), ("madame", "madam"), ("mesdames", "medam"), ("mademoiselle", "madmwazɛl"), ("mesdemoiselles", "medmwazɛl"), ("fils", "fis"),
    ("gars", "ɡa"), ("gens", "ʒɑ̃"), ("ami", "ami"), ("bébé", "bebe"), ("jean", "ʒɑ̃"), ("jeanne", "ʒan"), ("jeans", "ʤin"), ("paul", "pɔl"), ("michaël", "mikaɛl"), ("mickaël", "mikaɛl"), ("jésus", "ʒezy"),
    ("agnès", "aɲɛs"), ("inès", "inɛs"), ("nicolas", "nikɔla"), ("lucas", "lyka"), ("thomas", "tɔma"), ("hugo", "yɡo"), ("chloé", "klɔe"), ("alexis", "alɛksi"), ("félix", "feliks"), ("max", "maks"),
    ("david", "david"), ("alfred", "alfrɛd"), ("marc", "mark"), ("judas", "ʒyda"), ("satan", "satɑ̃"), ("roger", "rɔʒe"), ("benjamin", "bɛ̃ʒamɛ̃"), ("albert", "albɛr"), ("vincent", "vɛ̃sɑ̃"), ("thierry", "tjɛri"), ("élisabeth", "elizabɛt"),
    ("elisabeth", "elizabɛt"), ("judith", "ʒydit"), ("edith", "edit"), ("franck", "frɑ̃k"), ("jacques", "ʒak"), ("georges", "ʒɔrʒ"), ("neuilly", "nœji"),
    // The last letter is heard.
    ("hier", "jɛr"), ("hiver", "ivɛr"), ("mer", "mɛr"), ("fer", "fɛr"), ("cher", "ʃɛr"), ("fier", "fjɛr"), ("ver", "vɛr"), ("vers", "vɛr"), ("envers", "ɑ̃vɛr"), ("travers", "travɛr"),
    ("divers", "divɛr"), ("univers", "ynivɛr"), ("pervers", "pɛrvɛr"), ("revers", "rəvɛr"), ("tiers", "tjɛr"), ("enfer", "ɑ̃fɛr"), ("amer", "amɛr"), ("cancer", "kɑ̃sɛr"), ("super", "sypɛr"),
    ("hyper", "ipɛr"), ("laser", "lazɛr"), ("master", "mastɛr"), ("poster", "pɔstɛr"), ("hamster", "amstɛr"), ("éther", "etɛr"), ("outremer", "utrəmɛr"), ("gangster", "ɡɑ̃ɡstɛr"), ("cutter", "kytɛr"),
    ("container", "kɔ̃tɛnɛr"), ("joker", "ʒɔkɛr"), ("poker", "pɔkɛr"), ("starter", "startɛr"), ("server", "sɛrvɛr"), ("carter", "kartɛr"), ("bulldozer", "byldozɛr"), ("geyser", "ʒɛzɛr"),
    ("net", "nɛt"), ("internet", "ɛ̃tɛrnɛt"), ("intranet", "ɛ̃tranɛt"), ("but", "byt"), ("brut", "bryt"), ("chut", "ʃyt"), ("zut", "zyt"), ("mat", "mat"), ("granit", "ɡranit"), ("transit", "trɑ̃zit"),
    ("déficit", "defisit"), ("audit", "odit"), ("bit", "bit"), ("kit", "kit"), ("set", "sɛt"), ("reset", "risɛt"), ("dot", "dɔt"), ("scout", "skut"), ("gadget", "ɡaʤɛt"), ("concept", "kɔ̃sɛpt"),
    ("script", "skript"), ("rapt", "rapt"), ("accessit", "aksɛsit"), ("basket", "baskɛt"), ("cricket", "krikɛt"), ("prétérit", "preterit"), ("coït", "kɔit"), ("abrupt", "abrypt"), ("robot", "robo"),
    ("os", "ɔs"), ("ours", "urs"), ("mars", "mars"), ("jadis", "ʒadis"), ("gratis", "ɡratis"), ("oasis", "ɔazis"), ("iris", "iris"), ("tennis", "tɛnis"), ("maïs", "mais"), ("hélas", "elas"),
    ("atlas", "atlas"), ("bus", "bys"), ("autobus", "ɔtɔbys"), ("omnibus", "ɔmnibys"), ("virus", "virys"), ("antivirus", "ɑ̃tivirys"), ("campus", "kɑ̃pys"), ("bonus", "bɔnys"), ("malus", "malys"),
    ("cactus", "kaktys"), ("lapsus", "lapsys"), ("processus", "prɔsɛsys"), ("consensus", "kɔ̃sɛ̃sys"), ("focus", "fɔkys"), ("terminus", "tɛrminys"), ("sinus", "sinys"), ("prospectus", "prɔspɛktys"),
    ("versus", "vɛrsys"), ("cosmos", "kɔsmos"), ("albinos", "albinos"), ("rhinocéros", "rinɔseros"), ("tournevis", "turnəvis"), ("couscous", "kuskus"), ("blocus", "blɔkys"), ("détritus", "detritys"),
    ("fœtus", "fetys"), ("papyrus", "papirys"), ("humus", "ymys"), ("cirrus", "sirys"), ("hiatus", "jatys"), ("motus", "mɔtys"), ("angélus", "ɑ̃ʒelys"), ("lys", "lis"), ("mœurs", "mœrs"),
    ("bis", "bis"), ("cassis", "kasis"), ("clitoris", "klitɔris"), ("pénis", "penis"), ("métis", "metis"), ("oursin", "ursɛ̃"), ("pathos", "patos"), ("tétanos", "tetanos"), ("éros", "eros"), ("volubilis", "vɔlybilis"),
    ("index", "ɛ̃dɛks"), ("latex", "latɛks"), ("relax", "rəlaks"), ("mix", "miks"), ("fax", "faks"), ("silex", "silɛks"), ("thorax", "tɔraks"), ("phénix", "feniks"), ("remix", "rəmiks"), ("duplex", "dyplɛks"),
    ("sud", "syd"), ("raid", "rɛd"), ("stand", "stɑ̃d"), ("bled", "blɛd"), ("madrid", "madrid"), ("fjord", "fjɔrd"), ("caïd", "kaid"), ("covid", "kɔvid"), ("celluloïd", "sɛlylɔid"), ("tabloïd", "tablɔid"),
    ("donc", "dɔ̃k"), ("zinc", "zɛ̃ɡ"), ("cap", "kap"), ("handicap", "ɑ̃dikap"), ("stop", "stɔp"), ("top", "tɔp"), ("slip", "slip"), ("clip", "klip"), ("ketchup", "kɛʧœp"), ("pop", "pɔp"),
    ("hop", "ɔp"), ("hip", "ip"), ("zip", "zip"), ("bip", "bip"), ("flop", "flɔp"), ("step", "stɛp"), ("gang", "ɡɑ̃ɡ"), ("bug", "bœɡ"), ("cep", "sɛp"), ("croup", "krup"), ("gaz", "ɡaz"),
    ("quiz", "kwiz"), ("fez", "fɛz"), ("hertz", "ɛrts"), ("quartz", "kwarts"), ("biz", "biz"), ("islam", "islam"), ("bal", "bal"), ("chef", "ʃɛf"), ("mœuf", "mœf"), ("cerf-volant", "sɛrvɔlɑ̃"),
    // The last letter is not heard.
    ("clef", "kle"), ("nerf", "nɛr"), ("cerf", "sɛr"), ("œuf", "œf"), ("œufs", "ø"), ("bœufs", "bø"), ("outil", "uti"), ("gentil", "ʒɑ̃ti"), ("fusil", "fyzi"), ("sourcil", "sursi"), ("persil", "pɛrsi"),
    ("nombril", "nɔ̃bril"), ("coutil", "kuti"), ("saoul", "su"), ("soûl", "su"), ("cul", "ky"), ("pouls", "pu"), ("tabac", "taba"), ("estomac", "ɛstɔma"), ("porc", "pɔr"), ("croc", "kro"), ("clerc", "klɛr"),
    ("accroc", "akro"), ("caoutchouc", "kautʃu"), ("prompt", "prɔ̃"), ("exempt", "ɛɡzɑ̃"), ("respect", "rɛspɛ"), ("aspect", "aspɛ"), ("suspect", "syspɛ"), ("joug", "ʒu"), ("nez", "ne"), ("riz", "ri"),
    // Vowels that are written in another way.
    ("août", "ut"), ("oignon", "ɔɲɔ̃"), ("œil", "œj"), ("yeux", "jø"), ("paon", "pɑ̃"), ("faon", "fɑ̃"), ("taon", "tɑ̃"), ("poêle", "pwal"), ("moelle", "mwal"), ("moelleux", "mwalø"), ("pays", "pei"),
    ("paysage", "peizaʒ"), ("paysan", "peizɑ̃"), ("paysanne", "peizan"), ("abbaye", "abei"), ("mayonnaise", "majɔnɛz"), ("papaye", "papaj"), ("cobaye", "kɔbaj"), ("maya", "maja"), ("coyote", "kɔjɔt"),
    ("boycott", "bɔjkɔt"), ("goyave", "ɡɔjav"), ("aïe", "aj"), ("parfum", "parfœ̃"), ("rhum", "rɔm"), ("examen", "ɛɡzamɛ̃"), ("agenda", "aʒɛ̃da"), ("référendum", "referɛ̃dɔm"), ("mémento", "memɛ̃to"),
    ("pentagone", "pɛ̃taɡɔn"), ("appendice", "apɛ̃dis"), ("appendicite", "apɛ̃disit"), ("magenta", "maʒɛ̃ta"), ("placenta", "plasɛ̃ta"), ("solennel", "sɔlanɛl"), ("solennelle", "sɔlanɛl"), ("couenne", "kwan"),
    ("grosse", "ɡros"), ("grossir", "ɡrosir"), ("grossesse", "ɡrosɛs"), ("fosse", "fos"), ("fossé", "fose"), ("zone", "zon"), ("atome", "atom"), ("tome", "tom"), ("yaourt", "jaurt"), ("cuiller", "kɥijɛr"), ("drone", "dron"), ("cyclone", "siklon"), ("clone", "klon"),
    ("axiome", "aksjom"), ("idiome", "idjom"), ("gnome", "ɡnom"), ("chrome", "krom"), ("mot", "mo"), ("mots", "mo"), ("photo", "foto"), ("rosée", "roze"), ("europe", "ørɔp"), ("européen", "ørɔpeɛ̃"), ("européenne", "ørɔpeɛn"),
    ("euro", "øro"), ("euros", "øro"), ("jeudi", "ʒødi"), ("jeûne", "ʒøn"), ("déjeuner", "deʒœne"), ("feutre", "føtr"), ("neutre", "nøtr"), ("lieutenant", "ljøtnɑ̃"), ("peuh", "pø"), ("euh", "ø"), ("neveu", "nəvø"),
    ("heu", "ø"), ("hum", "œm"), ("eh", "e"), ("oh", "o"), ("ah", "a"), ("ha", "a"), ("hé", "e"), ("ouah", "wa"), ("waouh", "wau"), ("wahou", "wau"), ("oui", "wi"), ("ouïe", "wi"), ("ouest", "wɛst"),
    ("rébellion", "rebɛljɔ̃"), ("brouillon", "brujɔ̃"), ("tilleul", "tijœl"), ("noël", "nɔɛl"), ("canoë", "kanɔe"), ("zoo", "zo"), ("alcool", "alkɔl"), ("alcoolique", "alkɔlik"), ("diesel", "djezɛl"),
    ("œsophage", "ezɔfaʒ"), ("œdème", "edɛm"), ("vrai", "vrɛ"), ("quai", "kɛ"), ("gai", "ɡɛ"), ("balai", "balɛ"), ("délai", "delɛ"), ("essai", "esɛ"), ("mai", "mɛ"), ("lycée", "lise"), ("musée", "myze"),
    ("minerai", "minrɛ"), ("relai", "rəlɛ"), ("poignée", "pwaɲe"), ("poignet", "pwaɲɛ"), ("poignant", "pwaɲɑ̃"), ("gageure", "ɡaʒyr"), ("psaume", "psom"), ("saule", "sol"), ("album", "albɔm"),
    // An "e" that is heard, or is not.
    ("cela", "səla"), ("dessus", "dəsy"), ("dessous", "dəsu"), ("événement", "evɛnmɑ̃"), ("évènement", "evɛnmɑ̃"), ("lesquels", "lekɛl"), ("lesquelles", "lekɛl"), ("desquels", "dekɛl"), ("desquelles", "dekɛl"),
    ("vedette", "vədɛt"), ("médecin", "mɛdsɛ̃"), ("médecine", "mɛdsin"), ("ennemi", "ɛnmi"), ("revoir", "rəvwar"), ("au-dessus", "odəsy"), ("au-dessous", "odəsu"), ("ci-dessous", "sidəsu"), ("ci-dessus", "sidəsy"),
    ("celsius", "sɛlsjys"), ("extra", "ɛkstra"), ("ressusciter", "resysite"), ("interpeller", "ɛ̃tɛrpəle"), ("refrain", "rəfrɛ̃"), ("pesanteur", "pəzɑ̃tœr"), ("cetera", "setera"),
    ("veto", "veto"), ("intérim", "ɛ̃terim"), ("critérium", "kriterjɔm"), ("cafétéria", "kafeterja"), ("replay", "riplɛ"), ("requiem", "rekɥijɛm"), ("revolver", "revɔlvɛr"), ("senior", "senjɔr"), ("junior", "ʒynjɔr"),
    // Consonants that are written in another way.
    ("ville", "vil"), ("village", "vilaʒ"), ("tranquille", "trɑ̃kil"), ("lille", "lil"), ("gilles", "ʒil"), ("achille", "aʃil"), ("bacille", "basil"), ("pupille", "pypij"), ("capillaire", "kapilɛr"),
    ("aiguille", "ɛɡɥij"), ("linguistique", "lɛ̃ɡɥistik"), ("ambigu", "ɑ̃biɡy"), ("ambiguë", "ɑ̃biɡy"), ("ambiguïté", "ɑ̃biɡɥite"), ("aigu", "ɛɡy"), ("aiguë", "ɛɡy"), ("jaguar", "ʒaɡwar"), ("iguane", "iɡwan"),
    ("aquarium", "akwarjɔm"), ("équateur", "ekwatœr"), ("équation", "ekwasjɔ̃"), ("aquatique", "akwatik"), ("aquarelle", "akwarɛl"), ("quatuor", "kwatɥɔr"), ("square", "skwar"), ("adéquat", "adekwa"),
    ("quad", "kwad"), ("quorum", "kɔrɔm"), ("écho", "eko"), ("orchestre", "ɔrkɛstr"), ("orchidée", "ɔrkide"), ("archange", "arkɑ̃ʒ"), ("yacht", "jɔt"), ("lichen", "likɛn"), ("tech", "tɛk"), ("chaos", "kao"),
    ("machiavélique", "makjavelik"), ("diagnostic", "djaɡnɔstik"), ("diagnostiquer", "djaɡnɔstike"), ("stagner", "staɡne"), ("magnum", "maɡnɔm"), ("ignition", "iɡnisjɔ̃"), ("gnou", "ɡnu"),
    ("agnostique", "aɡnɔstik"), ("cognitif", "kɔɡnitif"), ("cognitive", "kɔɡnitiv"), ("asthme", "asm"), ("asthmatique", "asmatik"), ("isthme", "ism"), ("exempter", "ɛɡzɑ̃te"), ("dompter", "dɔ̃te"),
    ("longtemps", "lɔ̃tɑ̃"), ("bruxelles", "brysɛl"), ("auxerre", "osɛr"), ("wagon", "vaɡɔ̃"), ("patient", "pasjɑ̃"), ("patiente", "pasjɑ̃t"), ("impatient", "ɛ̃pasjɑ̃"), ("quotient", "kɔsjɑ̃"),
    ("inertie", "inɛrsi"), ("minutie", "minysi"), ("péripétie", "peripesi"), ("calvitie", "kalvisi"), ("alsace", "alzas"), ("subsister", "sybziste"), ("subside", "sybzid"), ("jersey", "ʒɛrzɛ"),
    ("fuchsia", "fyʃja"), ("transhumance", "trɑ̃zymɑ̃s"), ("schizophrène", "skizɔfrɛn"), ("bretzel", "brɛtzɛl"), ("pizza", "pidza"), ("pizzeria", "pidzerja"), ("mezzanine", "mɛdzanin"), ("damner", "dane"),
    ("spaghetti", "spaɡeti"), ("cappuccino", "kaputʃino"), ("ciao", "tʃao"), ("suggestion", "syɡʒɛstjɔ̃"), ("vraisemblable", "vrɛsɑ̃blabl"), ("susciter", "sysite"), ("gestuel", "ʒɛstɥɛl"),
    ("fuel", "fjul"), ("rush", "rœʃ"), ("volley", "vɔlɛ"), ("jockey", "ʒɔkɛ"), ("hockey", "ɔkɛ"), ("poney", "pɔnɛ"), ("rugby", "ryɡbi"), ("handball", "ɑ̃dbal"), ("football", "futbol"), ("baseball", "bɛzbol"),
    ("basket-ball", "baskɛtbol"), ("volley-ball", "vɔlɛbol"), ("iceberg", "ajsbɛrɡ"), ("clown", "klun"), ("sandwich", "sɑ̃dwitʃ"), ("steak", "stɛk"), ("toast", "tost"), ("kiwi", "kiwi"),
    // Two words that have become one.
    ("aujourd'hui", "oʒurdɥi"), ("peut-être", "pøtɛtr"), ("quelqu'un", "kɛlkœ̃"), ("quelques-uns", "kɛlkəzœ̃"), ("quelques-unes", "kɛlkəzyn"), ("rendez-vous", "rɑ̃devu"), ("est-ce", "ɛs"),
    ("c'est-à-dire", "sɛtadir"), ("vis-à-vis", "vizavi"), ("avant-hier", "avɑ̃tjɛr"), ("presqu'île", "prɛskil"), ("porc-épic", "pɔrkepik"), ("arc-en-ciel", "arkɑ̃sjɛl"), ("pot-au-feu", "pɔtofø"),
    ("tout-à-fait", "tutafɛ"), ("mot-clé", "mokle"), ("mots-clés", "mokle"), ("chef-d'œuvre", "ʃɛdœvr"), ("chefs-d'œuvre", "ʃɛdœvr"), ("sous-titre", "sutitr"), ("croque-monsieur", "krɔkməsjø"),
    // Places.
    ("paris", "pari"), ("reims", "rɛ̃s"), ("metz", "mɛs"), ("caen", "kɑ̃"), ("laon", "lɑ̃"), ("montréal", "mɔ̃real"), ("états-unis", "etazyni"), ("champs-élysées", "ʃɑ̃zelize"), ("saint-étienne", "sɛ̃tetjɛn"),
    ("new-york", "nujɔrk"), ("york", "jɔrk"), ("washington", "waʃiŋtɔn"), ("los", "lɔs"), ("angeles", "ɑ̃ʒəlɛs"), ("zurich", "zyrik"), ("munich", "mynik"), ("tchad", "tʃad"), ("guadeloupe", "ɡwadlup"),
    ("guatemala", "ɡwatemala"), ("texas", "tɛksas"), ("tunis", "tynis"), ("calais", "kalɛ"), ("israël", "israɛl"), ("aix", "ɛks"), ("cannes", "kan"), ("berlin", "bɛrlɛ̃"), ("amsterdam", "amstɛrdam"),
    ("delhi", "dɛli"), ("bombay", "bɔ̃bɛ"), ("mumbai", "mumbaj"), ("tokyo", "tɔkjo"), ("sydney", "sidnɛ"), ("miami", "mjami"), ("chicago", "ʃikaɡo"), ("renault", "rəno"), ("citroën", "sitrɔɛn"), ("peugeot", "pøʒo"),
    ("punjab", "pɛ̃ʤab"), ("pendjab", "pɛ̃ʤab"), ("mexique", "mɛksik"), ("mexico", "mɛksiko"), ("jura", "ʒyra"), ("rennes", "rɛn"), ("mans", "mɑ̃"), ("vaud", "vo"), ("quimper", "kɛ̃pɛr"), ("angers", "ɑ̃ʒe"),
    // Short forms and acronyms that are read like words.
    ("ok", "oke"), ("okay", "oke"), ("onu", "ony"), ("otan", "otɑ̃"), ("nasa", "naza"), ("ram", "ram"), ("rom", "rɔm"), ("smic", "smik"), ("sim", "sim"), ("gif", "ʒif"), ("pin", "pin"), ("iban", "ibɑ̃"),
    ("unesco", "ynɛsko"), ("sida", "sida"), ("fnac", "fnak"), ("ikea", "ikea"), ("fifa", "fifa"), ("uefa", "yefa"), ("captcha", "kaptʃa"), ("mégabit", "meɡabit"), ("gigabit", "ʒiɡabit"), ("com", "kɔm"), ("json", "ʒizɔn"), ("docx", "dɔks"), ("exe", "ɛɡze"), ("org", "ɔrɡ"), ("gouv", "ɡuv"), ("vpn", "vepeɛn"),
];

/// Names and computer words from other languages, as a Frenchman says them.
const NAMES: &[(&str, &str)] = &[
    ("autumn", "otɔm"), ("jarvis", "ʒarvis"), ("henry", "ɛnri"), ("wingman", "wiŋman"), ("skydive", "skajdajv"), ("youtube", "jutub"), ("google", "ɡuɡœl"), ("spotify", "spɔtifaj"), ("whatsapp", "watsap"),
    ("paint", "pɛnt"), ("notepad", "nɔtpad"), ("bluetooth", "blutus"), ("wifi", "wifi"), ("wi-fi", "wifi"), ("windows", "windoz"), ("microsoft", "mikrosɔft"), ("word", "wœrd"), ("excel", "ɛksɛl"),
    ("powerpoint", "pawœrpɔjnt"), ("outlook", "awtluk"), ("teams", "tims"), ("edge", "ɛʤ"), ("firefox", "fajœrfɔks"), ("netflix", "nɛtfliks"), ("facebook", "fɛjsbuk"), ("instagram", "instaɡram"),
    ("insta", "insta"), ("twitter", "twitœr"), ("tiktok", "tiktɔk"), ("discord", "diskɔrd"), ("zoom", "zum"), ("skype", "skajp"), ("telegram", "teleɡram"), ("messenger", "mɛsɛnʤœr"), ("gmail", "ʤimɛjl"),
    ("amazon", "amazɔn"), ("apple", "apœl"), ("iphone", "ajfɔn"), ("ipad", "ajpad"), ("ios", "iɔɛs"), ("android", "ɑ̃drɔid"), ("samsung", "samsuŋ"), ("steam", "stim"), ("twitch", "twitʃ"),
    ("photoshop", "fotoʃɔp"), ("github", "ɡitœb"), ("linux", "linyks"), ("unix", "yniks"), ("ubuntu", "ubuntu"), ("python", "pitɔ̃"), ("java", "ʒava"), ("javascript", "ʒavaskript"), ("chatgpt", "tʃatʒepete"),
    ("claude", "klod"), ("cortana", "kɔrtana"), ("alexa", "alɛksa"), ("siri", "siri"), ("gemini", "ʤemini"), ("copilot", "kɔpilɔt"), ("openai", "ɔpɛnɛjaj"), ("anthropic", "ɑ̃trɔpik"),
    ("groq", "ɡrɔk"), ("onedrive", "wandrajv"), ("dropbox", "drɔpbɔks"), ("drive", "drajv"), ("maps", "maps"), ("play", "plɛ"), ("store", "stɔr"), ("explorer", "ɛksplɔrœr"), ("deezer", "dizœr"),
    ("playstation", "plɛstɛʃœn"), ("xbox", "iksbɔks"), ("nintendo", "nintɛndo"), ("tesla", "tɛsla"), ("uber", "ybœr"), ("airbnb", "ɛrbiɛnbi"), ("paypal", "pɛpal"), ("wikipedia", "wikipedja"),
    ("wikipédia", "wikipedja"), ("bing", "biŋ"), ("reddit", "rɛdit"), ("slack", "slak"), ("linkedin", "linkɛdin"), ("pinterest", "pintɛrɛst"), ("snapchat", "snaptʃat"), ("adobe", "adɔb"), ("reader", "ridœr"),
    ("minecraft", "majnkraft"), ("fortnite", "fɔrtnajt"), ("roblox", "rɔblɔks"), ("disney", "diznɛ"), ("cloud", "klawd"), ("nvidia", "ɛnvidja"), ("intel", "intɛl"), ("sony", "sɔni"), ("chromebook", "krombuk"),
    ("macbook", "makbuk"), ("surface", "syrfas"), ("airpods", "ɛrpɔd"), ("bowie", "bowi"), ("beatles", "bitœls"), ("michael", "majkœl"), ("jackson", "ʤaksɔn"), ("elon", "ilɔn"), ("musk", "mœsk"), ("trump", "trœmp"),
    // Computer words.
    ("web", "wɛb"), ("mail", "mɛl"), ("email", "imɛl"), ("e-mail", "imɛl"), ("emails", "imɛl"), ("e-mails", "imɛl"), ("spam", "spam"), ("tweet", "twit"), ("smartphone", "smartfɔn"), ("podcast", "pɔdkast"),
    ("playlist", "plɛlist"), ("streaming", "strimiŋ"), ("gaming", "ɡɛmiŋ"), ("hashtag", "aʃtaɡ"), ("feedback", "fidbak"), ("hacker", "akœr"), ("bitcoin", "bitkɔjn"), ("desktop", "dɛsktɔp"), ("laptop", "laptɔp"),
    ("chat", "ʃa"), ("chats", "ʃa"), ("chatbot", "tʃatbɔt"), ("bot", "bɔt"), ("scan", "skan"), ("fan", "fan"), ("fans", "fan"), ("update", "œpdɛjt"), ("login", "lɔɡin"), ("plugin", "plœɡin"), ("widget", "widʒɛt"),
    ("screenshot", "skrinʃɔt"), ("wallpaper", "wolpɛjpœr"), ("touchpad", "tœtʃpad"), ("router", "rutœr"), ("driver", "drajvœr"), ("reboot", "ribut"), ("framework", "frɛmwœrk"), ("software", "sɔftwɛr"),
    ("hardware", "ardwɛr"), ("firmware", "fœrmwɛr"), ("malware", "malwɛr"), ("backup", "bakœp"), ("popup", "pɔpœp"), ("pop-up", "pɔpœp"), ("batch", "batʃ"), ("cookies", "kukiz"), ("cookie", "kuki"),
    ("online", "ɔnlajn"), ("offline", "ɔflajn"), ("live", "lajv"), ("like", "lajk"), ("likes", "lajk"), ("keyboard", "kibɔrd"), ("home", "om"), ("page", "paʒ"), ("site", "sit"), ("files", "fajls"), ("file", "fil"), ("open", "ɔpɛn"),
    ("source", "surs"), ("start-up", "startœp"), ("startup", "startœp"), ("app", "ap"), ("apps", "ap"), ("premium", "premjɔm"), ("shorts", "ʃɔrt"), ("reels", "rils"), ("stories", "stɔriz"), ("story", "stɔri"),
    ("design", "dizajn"), ("designer", "dizajnœr"), ("manager", "manaʤœr"), ("leader", "lidœr"), ("business", "biznɛs"), ("marketing", "markətiŋ"), ("meeting", "mitiŋ"), ("planning", "planiŋ"),
    ("brainstorming", "brɛnstɔrmiŋ"), ("deadline", "dɛdlajn"), ("freelance", "frilɑ̃s"), ("job", "ʤɔb"), ("jobs", "ʤɔb"), ("team", "tim"), ("boss", "bɔs"), ("weekend", "wikɛnd"), ("week-end", "wikɛnd"),
    ("shopping", "ʃɔpiŋ"), ("parking", "parkiŋ"), ("camping", "kɑ̃piŋ"), ("jogging", "ʤɔɡiŋ"), ("club", "klœb"), ("pub", "pyb"), ("burger", "bœrɡœr"), ("hamburger", "ɑ̃burɡœr"), ("fast-food", "fastfud"),
    ("ctrl", "kɔ̃trol"), ("alt", "alt"), ("shift", "ʃift"), ("suppr", "syprim"), ("échap", "eʃap"), ("esc", "ɛskap"), ("defender", "difɛndœr"), ("cool", "kul"), ("look", "luk"), ("show", "ʃo"), ("interview", "ɛ̃tɛrvju"), ("tramway", "tramwɛ"), ("hello", "ɛlo"), ("bye", "baj"), ("wow", "waw"), ("puzzle", "pœzl"), ("challenge", "ʃalɑ̃ʒ"),
    ("rock", "rɔk"), ("rap", "rap"), ("jazz", "ʤaz"), ("blues", "bluz"), ("t-shirt", "tiʃœrt"), ("sweat", "swit"), ("baby", "bebi"), ("happy", "api"), ("birthday", "bœrsdɛ"), ("game", "ɡɛm"), ("games", "ɡɛms"),
    ("harry", "ari"), ("potter", "pɔtɛr"), ("star", "star"), ("wars", "wɔrs"), ("batman", "batman"), ("james", "ʤɛms"), ("john", "ʤɔn"), ("smith", "smis"), ("new", "nju"), ("the", "zə"), ("of", "ɔf"),
];

/// What the letters are called.
const LETTERS: &[(char, &str)] = &[
    ('a', "a"), ('b', "be"), ('c', "se"), ('d', "de"), ('e', "ø"), ('f', "ɛf"), ('g', "ʒe"), ('h', "aʃ"), ('i', "i"), ('j', "ʒi"), ('k', "ka"), ('l', "ɛl"), ('m', "ɛm"), ('n', "ɛn"), ('o', "o"), ('p', "pe"),
    ('q', "ky"), ('r', "ɛr"), ('s', "ɛs"), ('t', "te"), ('u', "y"), ('v', "ve"), ('w', "dubləve"), ('x', "iks"), ('y', "iɡrɛk"), ('z', "zɛd"),
];

/// How letters are read: what stands before, the letters, what stands behind,
/// and the sound. The first one that fits is taken. In what stands around,
/// `#` is the end of the word, `$` the end or a last "s", `V` a vowel, `C` a
/// consonant, `F` a vowel that makes "c" soft, `N` whatever leaves a vowel before
/// "n" nasal, `D` a double consonant, `L` two letters that begin a syllable
/// together, and `|` stands between two possibilities. In the sounds, `O` and `E`
/// are "o" and "eu", which are open or closed: `shape` decides that.
const RULES: &[(&str, &str, &str, &str)] = &[
    ("", "aient", "#", "ɛ"), ("", "ain", "N", "ɛ̃"), ("", "aim", "N", "ɛ̃"), ("", "aill", "V", "aj"), ("", "ail", "$", "aj"), ("", "aî", "", "ɛ"), ("r", "ai", "#", "e"), ("", "ai", "", "ɛ"),
    ("", "ay", "V", "ɛj"), ("", "ay", "", "ɛ"), ("", "au", "r", "ɔ"), ("", "au", "", "o"), ("", "aû", "", "o"), ("", "am", "#", "am"), ("", "am", "N", "ɑ̃"), ("", "an", "N", "ɑ̃"), ("", "a", "", "a"),
    ("", "à", "", "a"), ("", "â", "", "a"), ("", "æ", "", "e"),
    ("m", "b", "$", ""), ("", "b", "s|t", "p"), ("", "b", "", "b"),
    ("", "cch", "", "k"), ("", "ccueill", "", "kœj"), ("", "ccueil", "", "kœj"), ("", "cc", "F", "ks"), ("", "cqu", "V", "k"), ("", "ck", "", "k"), ("", "ch", "r|l|n", "k"), ("psy", "ch", "", "k"), ("#ar", "ch", "é|aï", "k"), ("#", "ch", "œ|oe|or|ol|ao|arism", "k"),
    ("", "ch", "", "ʃ"), ("in", "ct", "$", ""), ("n", "c", "$", ""), ("", "cueill", "", "kœj"), ("", "cueil", "", "kœj"), ("", "c", "F", "s"), ("", "c", "", "k"), ("", "ç", "", "s"),
    ("", "d", "$", ""), ("", "d", "", "d"),
    ("", "eau", "", "o"), ("", "euill", "V", "œj"), ("", "euil", "$", "œj"), ("", "eu", "", "E"), ("", "eû", "", "E"), ("", "eill", "V", "ɛj"), ("", "eil", "$", "ɛj"), ("", "ein", "N", "ɛ̃"), ("", "eim", "N", "ɛ̃"),
    ("", "ei", "", "ɛ"), ("", "ey", "V", "ɛj"), ("", "ey", "", "ɛ"), ("i|é|y", "en", "$", "ɛ̃"), ("vi|ti", "en", "t#|d", "ɛ̃"), ("#bi", "en", "N", "ɛ̃"), ("moy|doy", "en", "N", "ɛ̃"), ("", "emm", "ent#", "am"),
    ("#", "emm", "V", "ɑ̃m"), ("#", "enn", "u", "ɑ̃n"), ("#", "en", "i|o", "ɑ̃n"), ("", "em", "#", "ɛm"), ("", "em", "N", "ɑ̃"), ("", "en", "#", "ɛn"), ("", "en", "N", "ɑ̃"), ("sp", "ect", "$", "ɛ"),
    ("", "er", "#|s#", "e"), ("", "ez", "#", "e"), ("", "et", "$", "ɛ"), ("i", "ed", "$", "e"), ("", "es", "#", ""), ("", "e", "#", ""), ("#r", "e", "ss", "ə"), ("#", "e", "ff|ss", "e"),
    ("#|#h|#in|#co|#ré|#pré", "ex", "V|h", "ɛɡz"), ("", "exc", "F", "ɛks"), ("", "e", "x", "ɛ"), ("t", "e", "ch", "ɛ"), ("", "e", "D", "ɛ"), ("qu|gu", "e", "CV|L", "ə"), ("V", "e", "CV", ""), ("", "e", "CV|L", "ə"),
    ("", "e", "V", ""), ("", "e", "", "ɛ"), ("", "é", "", "e"), ("", "è", "", "ɛ"), ("", "ê", "", "ɛ"), ("", "ë", "", "ɛ"),
    ("", "f", "", "f"),
    ("", "gn", "", "ɲ"), ("", "gg", "F", "ɡʒ"), ("n|i", "gt", "$", ""), ("n", "gt", "", "t"), ("", "gueill", "", "ɡœj"), ("", "gueil", "", "ɡœj"), ("", "gu", "F|ant|ons", "ɡ"), ("", "ge", "a|o|â|ô", "ʒ"),
    ("", "g", "F", "ʒ"), ("n|r", "g", "$", ""), ("", "g", "", "ɡ"),
    ("", "h", "", ""),
    ("#|#m|#v|osc|dist|vac|inst|tranqu", "ill", "", "il"), ("", "ill", "V", "ij"), ("", "ing", "$", "iŋ"), ("", "im", "#", "im"), ("", "im", "N", "ɛ̃"), ("", "in", "N", "ɛ̃"), ("", "i", "", "i"), ("", "î", "", "i"),
    ("", "ï", "", "i"),
    ("", "j", "", "ʒ"), ("", "k", "", "k"), ("", "l", "", "l"),
    ("to|da", "mn", "e|é|a", "n"), ("", "m", "", "m"), ("", "n", "", "n"), ("", "ñ", "", "ɲ"),
    ("", "oeu", "", "E"), ("", "œu", "", "E"), ("", "œ", "", "e"), ("", "oin", "N", "wɛ̃"), ("", "oî", "", "wa"), ("", "oy", "V", "waj"), ("", "oy", "", "wa"), ("", "oi", "", "wa"), ("", "ouill", "V", "uj"),
    ("", "ouil", "$", "uj"), ("", "ou", "", "u"), ("", "où", "", "u"), ("", "oû", "", "u"), ("c", "oo", "", "ɔɔ"), ("", "oo", "", "u"), ("", "ompt", "", "ɔ̃t"), ("", "om", "N", "ɔ̃"), ("", "on", "N", "ɔ̃"),
    ("", "ô", "", "o"), ("", "o", "", "O"),
    ("", "ph", "", "f"), ("", "p", "$", ""), ("m", "p", "t|s#", ""), ("scul|#ba", "p", "t", ""), ("", "p", "", "p"),
    ("", "qu", "V|#", "k"), ("", "q", "", "k"),
    ("", "r", "", "r"),
    ("", "sch", "", "ʃ"), ("", "sc", "F", "s"), ("", "sh", "", "ʃ"), ("", "ss", "", "s"), ("vrai|para|anti|tourne|#contre|#auto|#a", "s", "embl|ol|oc|ept|ym", "s"), ("V|tran", "s", "V", "z"), ("dé", "s", "h", "z"),
    ("", "s", "#", ""), ("", "s", "", "s"),
    ("", "th", "", "t"), ("", "tch", "", "ʧ"), ("s", "t", "$", "t"), ("c", "t", "$", "t"), ("s|x", "t", "i", "t"), ("", "t", "ion", "s"), ("", "t", "ia|iel|ieux|ieus", "s"), ("a|ra", "t", "ie$|ien", "s"),
    ("#égyp|#mar|#véni|#ini", "t", "i", "s"), ("", "t", "$", ""), ("", "t", "", "t"),
    ("", "un", "N", "œ̃"), ("", "um", "#", "ɔm"), ("", "um", "N", "œ̃"), ("", "uy", "V", "ɥij"), ("", "uy", "", "ɥi"), ("", "u", "", "y"), ("", "û", "", "y"), ("", "ù", "", "y"), ("", "ü", "", "y"),
    ("", "v", "", "v"), ("", "w", "", "w"),
    ("", "x", "#", ""), ("#", "x", "", "ɡz"), ("", "xc", "F", "ks"), ("", "x", "", "ks"),
    ("#", "y", "V", "j"), ("", "yn", "N", "ɛ̃"), ("", "ym", "N", "ɛ̃"), ("V", "y", "V", "j"), ("", "y", "", "i"), ("", "ÿ", "", "i"),
    ("", "z", "$", ""), ("", "z", "", "z"),
];

/// In most words with "-ent", these letters are the end of a verb and are not
/// heard: "ils parlent". In these ones and in those with "-ment", they are.
const ENT: &str = " cent pourcent récent décent indécent innocent accent adolescent effervescent convalescent absent présent omniprésent dent trident accident incident président résident évident prudent imprudent \
    précédent occident confident ardent strident différent indifférent parent apparent transparent concurrent torrent cohérent incohérent adhérent inhérent référent argent agent urgent intelligent sergent régent \
    contingent convergent divergent négligent diligent exigent indulgent détergent gent talent lent violent excellent équivalent polyvalent ambivalent insolent turbulent opulent somnolent virulent relent \
    continent permanent éminent imminent pertinent impertinent proéminent abstinent vent souvent avent auvent couvent paravent fervent content mécontent compétent incompétent impotent omnipotent latent pénitent \
    intermittent fréquent conséquent éloquent influent affluent confluent client patient impatient orient récipient ingrédient quotient efficient conscient inconscient subconscient coefficient escient déficient \
    expédient gradient serpent arpent sent ressent consent pressent ment dément repent laurent vincent florent kent gent moment vient tient ";
/// These ones are both: "un président", "ils président".
const BOTH: &str = " président excellent content violent négligent affluent convergent divergent résident précédent couvent équivalent parent ";
/// And here "-ment" is the end of a verb.
const MENT: &str = " aiment forment ferment dorment affirment confirment nomment consomment estiment expriment impriment suppriment programment animent fument informent transforment endorment consument assument \
    résument présument allument rallument parfument enferment renferment referment charment déforment réforment proclament réclament acclament entament blâment sèment arment alarment filment calment gomment \
    dépriment compriment riment enflamment raniment renomment surnomment chôment embaument ";

/// No word is linked with these ones, although they begin with a vowel, and "h"
/// here counts as a consonant. They are the beginnings of words.
const APART: &[&str] = &[
    "haut", "hauss", "huit", "onz", "hasard", "honte", "hont", "hain", "haï", "halt", "hach", "hall", "hamster", "handi", "handb", "hanch", "harc", "hard", "haricot", "harnais", "harp", "hât", "hein", "hériss", "hernie",
    "heurt", "hibou", "hideu", "hiérarch", "hockey", "holland", "homard", "hongr", "hoquet", "hors", "hot", "houbl", "housse", "hublot", "huée", "hurl", "hutte", "harry", "hack", "hash", "hangar", "hant", "happ", "héron",
    "hêtre", "hobby", "hit", "hub", "hamburger", "hamac", "hameau", "oui", "ouah", "ouist", "yaourt", "yacht", "euh",
];

/// French words that are often written in capital letters, but are not spelled.
const LOUD: &str = " non oui pas des les une mes tes ses ces nos vos est sur par pour dans avec sans mais tout tous très bien fin mot feu jeu eau vin été ici ils mon ton son que qui moi toi lui stop zut chut non ";

static KNOWN: LazyLock<HashMap<&str, String>> = LazyLock::new(|| [SMALL, WORDS, NAMES].concat().into_iter().rev().map(|(w, p)| (w, p.replace('r', "ʁ").replace("tʃ", "ʧ").replace("dʒ", "ʤ"))).collect());
static UNSTRESSED: LazyLock<HashSet<&str>> = LazyLock::new(|| SMALL.iter().map(|(w, _)| *w).collect());

fn among(list: &str, word: &str) -> bool {
    !word.is_empty() && list.split(' ').any(|w| w == word)
}

fn is_vowel(c: char) -> bool {
    "aeiouyàâäéèêëîïôöùûüœæÿ".contains(c)
}

fn is_consonant(c: char) -> bool {
    c.is_alphabetic() && !is_vowel(c)
}

/// Does this stand in the word from here on?
fn behind(pattern: &str, w: &[char], mut at: usize) -> bool {
    for p in pattern.chars() {
        let (c, next) = (w.get(at).copied(), w.get(at + 1).copied());
        let fits = match p {
            '#' => c.is_none(),
            '$' => c.is_none() || (c == Some('s') && next.is_none()),
            'V' => c.is_some_and(is_vowel),
            'C' => c.is_some_and(is_consonant),
            'F' => c.is_some_and(|c| "eéèêëiîïyæ".contains(c)),
            'N' => c.is_none_or(|c| is_consonant(c) && !"nmh".contains(c)),
            'D' => c == next && c.is_some_and(is_consonant),
            'L' => match (c, next) {
                (Some(a), Some(b)) => ("bcdfgptv".contains(a) && "rl".contains(b) && w.get(at + 2).is_some_and(|c| is_vowel(*c))) || matches!((a, b), ('c' | 'p' | 't', 'h') | ('g', 'n') | ('q', 'u')),
                _ => false,
            },
            p => c == Some(p),
        };
        if !fits {
            return false;
        }
        at += 1;
    }
    true
}

/// Does this stand in the word before this place?
fn before(pattern: &str, w: &[char], at: usize) -> bool {
    pattern.chars().rev().enumerate().all(|(i, p)| {
        let c = at.checked_sub(i + 1).and_then(|i| w.get(i)).copied();
        match p {
            '#' => c.is_none(),
            'V' => c.is_some_and(is_vowel),
            p => c == Some(p),
        }
    })
}

/// The word by the rules, without a stress.
fn read(word: &str, many: bool) -> String {
    let mut w: Vec<char> = word.chars().collect();
    let verb = word.ends_with("ent")
        && w.len() > 4
        && !word.ends_with("aient")
        && match among(BOTH, word) {
            true => many,
            false if word.ends_with("ment") => among(MENT, word),
            false => !among(ENT, word) && !word.ends_with("vient") && !word.ends_with("tient"),
        };
    if verb {
        w.truncate(w.len() - 2);
    }
    let (mut out, mut i) = (String::new(), 0);
    while i < w.len() {
        let rule = RULES.iter().find(|(b, letters, a, _)| {
            letters.chars().enumerate().all(|(k, c)| w.get(i + k) == Some(&c)) && b.split('|').any(|b| before(b, &w, i)) && a.split('|').any(|a| behind(a, &w, i + letters.chars().count()))
        });
        let Some((_, letters, _, sound)) = rule else {
            out += foreign(w[i]);
            i += 1;
            continue;
        };
        out += sound;
        i += letters.chars().count();
        // Two of the same are one.
        if i > 0 && w.get(i) == w.get(i - 1) && w.get(i).is_some_and(|c| is_consonant(*c)) && letters.chars().count() == 1 {
            // The end of the word is still the end.
            i += 1;
        }
    }
    shape(&out)
}

/// Letters that French does not have.
fn foreign(c: char) -> &'static str {
    match c {
        'á' | 'ã' | 'å' | 'ā' => "a",
        'ä' => "ɛ",
        'í' | 'ī' | 'ı' => "i",
        'ó' | 'õ' | 'ō' => "o",
        'ö' | 'ø' => "ø",
        'ú' | 'ū' => "u",
        'ß' | 'ś' => "s",
        'š' | 'ş' => "ʃ",
        'ž' => "ʒ",
        'č' | 'ć' => "ʧ",
        'ł' => "l",
        _ => "",
    }
}

fn sings(c: char) -> bool {
    "aeiouyɛœøɔɑəOE".contains(c)
}

/// What depends on the sounds around: open and closed vowels, "i", "u" and "ou"
/// before a vowel, and an "e" that falls silent.
fn shape(raw: &str) -> String {
    let r: Vec<char> = raw.replace('r', "ʁ").chars().collect();
    let mut out: Vec<char> = Vec::new();
    for (i, &c) in r.iter().enumerate() {
        let next = r.get(i + 1).copied();
        let sung = next.is_some_and(sings);
        // "oublier" and "cruel" would have three consonants in a row.
        let heavy = matches!(out[..], [.., a, 'ʁ' | 'l'] if "pbtdkɡfv".contains(a));
        match c {
            'O' => out.push(if matches!(next, None | Some('z')) || (next == Some('s') && r.get(i + 2) == Some(&'i') && r.get(i + 3) == Some(&'ɔ')) { 'o' } else { 'ɔ' }),
            'E' => out.push(if next.is_some_and(|c| "ʁlfvnpbjmɡ".contains(c)) { 'œ' } else { 'ø' }),
            'i' if sung && heavy => out.extend(['i', 'j']),
            'i' if sung => out.push('j'),
            'y' if sung && (!heavy || next == Some('i')) => out.push('ɥ'),
            'u' if sung && !heavy => out.push('w'),
            'ə' => {
                let vowel = |c: &char| sings(*c);
                // One consonant before and one behind: "samedi", but "vendredi" and "atelier".
                let alone = out.len() >= 2 && out.iter().any(vowel) && !sings(out[out.len() - 1]) && (sings(out[out.len() - 2]) || out[out.len() - 2] == '\u{303}');
                let light = next.is_some_and(|c| !sings(c)) && r.get(i + 2).is_some_and(|c| vowel(c) || *c == 'w') && !(r.get(i + 2) == Some(&'i') && r.get(i + 3).is_some_and(vowel));
                if !(alone && light) {
                    out.push('ə');
                }
            }
            c => out.push(c),
        }
    }
    out.into_iter().collect()
}

/// With the stress before the last vowel.
fn stressed(sounds: &str) -> String {
    let place = sounds.char_indices().rev().find(|(_, c)| sings(*c) && *c != 'ə').or_else(|| sounds.char_indices().rev().find(|(_, c)| *c == 'ə'));
    match place {
        Some((i, _)) if !sounds.contains('ˈ') => format!("{}ˈ{}", &sounds[..i], &sounds[i..]),
        _ => sounds.to_string(),
    }
}

/// Is it a word that only an English speaker would write?
fn is_english(w: &str) -> bool {
    let ends = ["ing", "ings", "sh", "th", "ty", "ry", "ly", "dy", "ny", "my", "ey", "ay", "ware", "ness"];
    let inside = ["w", "oo", "ee", "sh", "gh", "kn"];
    w.len() > 3 && w.is_ascii() && (ends.iter().any(|e| w.ends_with(e)) || inside.iter().any(|e| w.contains(e)))
}

/// An English word as a Frenchman says it.
fn from_english(w: &str) -> String {
    let all: String = super::english_sounds(w).into_iter().map(|s| s.phonemes).collect();
    let mut out = String::new();
    for c in all.chars() {
        let sound = match c {
            'ɹ' | 'r' => "ʁ",
            'æ' | 'ɐ' | 'ɑ' | 'ɒ' => "a",
            'ʌ' | 'ɜ' => "œ",
            'ɚ' => "œʁ",
            'ə' => "œ",
            'ᵊ' => "ə",
            'ɪ' | 'ᵻ' => "i",
            'ʊ' => "u",
            'O' | 'Q' => "o",
            'A' => "ɛj",
            'I' => "aj",
            'W' => "aw",
            'Y' => "ɔj",
            'θ' => "s",
            'ð' => "z",
            'ɾ' | 'T' | 'ʔ' => "t",
            'h' | 'ː' | 'ˈ' | 'ˌ' | ' ' => "",
            c if "bdfijklmnpstuvwzɔɛŋɡʃʒʤʧeo".contains(c) => {
                out.push(c);
                ""
            }
            _ => "",
        };
        out += sound;
    }
    out
}

/// "É" can be written with two characters. Everything in small letters.
fn plain_key(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let whole = match (out.chars().next_back(), c) {
            (Some('e'), '\u{301}') => 'é',
            (Some('e'), '\u{300}') => 'è',
            (Some('e'), '\u{302}') => 'ê',
            (Some('e'), '\u{308}') => 'ë',
            (Some('a'), '\u{300}') => 'à',
            (Some('a'), '\u{302}') => 'â',
            (Some('u'), '\u{300}') => 'ù',
            (Some('u'), '\u{302}') => 'û',
            (Some('o'), '\u{302}') => 'ô',
            (Some('i'), '\u{302}') => 'î',
            (Some('i'), '\u{308}') => 'ï',
            (Some('c'), '\u{327}') => 'ç',
            (_, '\u{2019}' | '\u{2BC}' | '`') => {
                out.push('\'');
                continue;
            }
            (_, '\u{2010}' | '\u{2011}') => {
                out.push('-');
                continue;
            }
            (_, '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200D}') => continue,
            _ => {
                out.push(c);
                continue;
            }
        };
        out.pop();
        out.push(whole);
    }
    out.replace("oeu", "œu").replace("oeil", "œil")
}

/// A word that stands in a table, or the plural of one.
fn known(key: &str) -> Option<&'static str> {
    let one = || key.strip_suffix(['s', 'x']).filter(|w| w.chars().count() > 2 && !w.ends_with('s')).and_then(|w| KNOWN.get(w));
    KNOWN.get(key).or_else(one).map(String::as_str)
}

fn letters(key: &str) -> String {
    // Without a stress on both, "IA" would be one syllable.
    let stress = if key.chars().all(is_vowel) && key.len() > 1 { "ˈ" } else { "" };
    key.chars().filter_map(|c| LETTERS.iter().find(|l| l.0 == c)).map(|l| format!("{stress}{}", l.1.replace('r', "ʁ"))).collect()
}

/// A piece of the text: a word, a part of one with its apostrophe or hyphen, or
/// marks.
#[derive(Default)]
struct Piece {
    text: String,
    /// In small letters, without the apostrophe or hyphen. Empty for marks.
    key: String,
    /// The apostrophe or hyphen that ties it to the next one.
    tie: Option<char>,
    space: bool,
    sounds: String,
}

/// Capital letters that are said one after the other: "USB", but not "ONU".
fn is_spelled(text: &str, key: &str) -> bool {
    let caps = text.strip_suffix('s').filter(|t| t.chars().count() > 1).unwrap_or(text);
    let n = caps.chars().count();
    let key = key.strip_suffix('s').filter(|_| caps.len() < text.len()).unwrap_or(key);
    if !caps.chars().all(|c| c.is_ascii_uppercase()) || among(LOUD, key) || n > 6 {
        return false;
    }
    let hard = !key.contains(|c| "aeiouy".contains(c)) || ["ht", "sn", "rt", "ptv", "tml", "dmi", "dp", "tp"].iter().any(|h| key.contains(h));
    match n {
        1 => !"AYO".contains(caps),
        2 | 3 => !KNOWN.contains_key(key) || UNSTRESSED.contains(key),
        _ => hard && !KNOWN.contains_key(key),
    }
}

/// The phonemes of one word that stands alone, without a stress.
fn alone(text: &str, key: &str, many: bool, loud: bool) -> String {
    if !loud && is_spelled(text, key) {
        // "PCs"
        return letters(key.strip_suffix('s').filter(|_| text.ends_with('s')).unwrap_or(key));
    }
    if let Some(sounds) = known(key) {
        return sounds.to_string();
    }
    if key.starts_with(|c: char| c.is_ascii_digit()) {
        let words = key.parse().map_or_else(|_| key.chars().filter_map(|c| c.to_digit(10)).map(|d| number(d.into())).collect::<Vec<_>>().join(" "), number);
        return sounds(&words).into_iter().map(|s| s.phonemes + if s.whitespace { " " } else { "" }).collect();
    }
    // "x", "txt" and "html", but not "pff"
    let all: Vec<char> = key.chars().collect();
    if all.len() < 6 && !all.iter().any(|c| is_vowel(*c)) && !all.windows(2).any(|c| c[0] == c[1]) {
        return letters(key);
    }
    if is_english(key) {
        let said = from_english(text);
        if !said.is_empty() {
            return said;
        }
    }
    read(key, many)
}

/// The words and marks of the text, without their sounds.
fn pieces(text: &str) -> Vec<Piece> {
    let all: Vec<char> = text.chars().collect();
    let letter = |i: usize| all.get(i).is_some_and(|c| c.is_alphabetic() || ('\u{300}'..='\u{36F}').contains(c));
    let digit = |i: usize| all.get(i).is_some_and(char::is_ascii_digit);
    let tie = |i: usize| all.get(i).is_some_and(|c| "'\u{2019}\u{2BC}-\u{2010}\u{2011}".contains(*c));
    let (mut out, mut i) = (Vec::<Piece>::new(), 0);
    while i < all.len() {
        if all[i].is_whitespace() {
            match out.last_mut() {
                Some(p) if !p.space => p.space = true,
                _ => out.push(Piece { space: true, ..Default::default() }),
            }
            i += 1;
            continue;
        }
        let from = i;
        if digit(i) {
            while digit(i) {
                i += 1;
            }
            let text: String = all[from..i].iter().collect();
            out.push(Piece { key: text.clone(), text, ..Default::default() });
        } else if letter(i) {
            // As much as belongs together: "qu'est-ce".
            let mut ends = Vec::new();
            while letter(i) || (tie(i) && letter(i + 1)) {
                if tie(i) {
                    ends.push(i);
                }
                i += 1;
            }
            ends.push(i);
            let mut at = from;
            while at < i {
                // The whole rest, if it is one word, or else up to the next tie.
                let rest = plain_key(&all[at..i].iter().collect::<String>());
                let end = if rest.contains(['\'', '-']) && known(&rest).is_some() { i } else { ends.iter().copied().find(|e| *e > at).unwrap_or(i) };
                let to = if end < i { end + 1 } else { i };
                let tie = all.get(end).filter(|_| end < i).map(|c| if "-\u{2010}\u{2011}".contains(*c) { '-' } else { '\'' });
                out.push(Piece { text: all[at..to].iter().collect(), key: plain_key(&all[at..end].iter().collect::<String>()), tie, ..Default::default() });
                at = to;
            }
        } else {
            i += 1;
            while all[from] == '.' && all.get(i) == Some(&'.') {
                i += 1;
            }
            out.push(Piece { text: all[from..i].iter().collect(), ..Default::default() });
        }
    }
    out
}

/// A mark as Kokoro knows it.
fn mark(text: &str) -> &'static str {
    match text {
        "." => ".",
        "," | "(" | ")" => ",",
        "!" => "!",
        "?" => "?",
        ":" => ":",
        ";" => ";",
        "\u{2013}" | "\u{2014}" => "\u{2014}",
        t if t == "\u{2026}" || t.starts_with("..") => "\u{2026}",
        _ => "",
    }
}

/// What an adjective or a small word says before a vowel, if that is more than
/// it says alone: "les amis", "un ami", "premier étage".
fn linked(p: &[Piece], i: usize) -> Option<String> {
    let (me, next) = (&p[i], p.get(i + 1)?);
    let (w, n) = (me.key.as_str(), next.key.as_str());
    let last = i.checked_sub(1).and_then(|j| p.get(j)).map_or("", |p| p.key.as_str());
    let hyphen = me.tie == Some('-');
    let counts = |w: &str| ["un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "onze"].contains(&w);
    let vowel = next.sounds.starts_with(sings) || (next.sounds.starts_with(['j', 'w', 'ɥ']) && n.starts_with(['h', 'o', 'y', 'i']));
    let vowel = vowel && !APART.iter().any(|a| n.starts_with(a)) && !["héros", "halo"].contains(&n) && !(n == "un" && ["cent", "vingts"].contains(&w));
    let sums = |w: &str| !w.is_empty() && (ONES.contains(&w) || TENS.contains(&w));
    // The number is alone: "j'en veux six."
    let closed = n.is_empty() || ["et", "ou", "virgule", "plus", "moins", "sur", "sont", "est", "font", "fait", "égale", "pas"].contains(&n);
    match w {
        "six" | "dix" if hyphen && n == "neuf" => return Some(format!("{}z", &KNOWN[w][..KNOWN[w].len() - 1])),
        "six" | "dix" if vowel && !closed && !["à", "au"].contains(&n) => return Some(format!("{}z", &KNOWN[w][..KNOWN[w].len() - 1])),
        "dix" if hyphen && n == "huit" => return Some("diz".into()),
        "dix" if hyphen => return Some("dis".into()),
        "six" | "dix" if !closed => return Some(KNOWN[w][..KNOWN[w].len() - 1].to_string()),
        "huit" if !closed && !vowel => return Some("ɥi".into()),
        "neuf" if ["heures", "ans", "hommes", "autres"].contains(&n) => return Some("nœv".into()),
        // "Vingt-deux", but "quatre-vingt-deux".
        "vingt" if hyphen && counts(n) && last != "quatre" => return Some("vɛ̃t".into()),
        "vingt" if n == "et" || (vowel && !hyphen) => return Some("vɛ̃t".into()),
        "plus" if n.is_empty() && ["en", "de", "le", "au"].contains(&last) => return Some("plys".into()),
        "plus" if (sums(n) && (n != "un" || sums(last))) || (next.text.chars().count() == 1 && next.text.chars().all(char::is_uppercase)) => return Some("plys".into()),
        "tous" if !["les", "ces", "mes", "tes", "ses", "nos", "vos", "leurs", "deux", "trois", "quatre", "droits"].contains(&n) => return Some("tus".into()),
        "est" if last == "l" && ["", "de", "du"].contains(&n) || ["nord", "sud"].contains(&last) => return Some("ɛst".into()),
        _ => {}
    }
    if !vowel {
        return None;
    }
    // A verb and its pronoun: "peut-on", "allez-y".
    if hyphen && ["il", "ils", "elle", "elles", "on", "y", "en"].contains(&n) {
        let end = match w.chars().next_back() {
            Some('d' | 't') if !me.sounds.ends_with('t') => "t",
            Some('s' | 'x' | 'z') if !me.sounds.ends_with(['s', 'z']) => "z",
            _ => "",
        };
        return Some(format!("{}{end}", me.sounds));
    }
    if hyphen && !matches!(w, "vingts" | "tout" | "sous" | "bien" | "saint") {
        return None;
    }
    if ["et", "ou"].contains(&n) && w != "quand" {
        return None;
    }
    let tied = i > 0 && p[i - 1].tie == Some('-');
    let far = ["à", "au", "aux", "avec", "aussi", "après", "avant", "un", "une", "ici", "alors", "est", "en"].contains(&n);
    let link = match w {
        "les" | "des" | "ces" | "mes" | "tes" | "ses" | "nos" | "vos" | "leurs" | "aux" | "quelques" | "plusieurs" | "certains" | "certaines" | "différents" | "différentes" | "autres" | "quels" | "quelles" | "petits"
        | "petites" | "grands" | "grandes" | "bons" | "bonnes" | "beaux" | "belles" | "nouveaux" | "nouvelles" | "vieux" | "gros" | "anciens" | "anciennes" | "premiers" | "premières" | "derniers" | "dernières" | "cents" | "vingts" | "deux" | "trois" => {
            if tied && w == "les" || (far && !matches!((w, n), (_, "après" | "avant") | ("les", "un" | "une"))) { "" } else { "z" }
        }
        "très" | "dans" | "sans" | "sous" => "z",
        "chez" if !far => "z",
        "nous" | "vous" | "ils" | "elles" if !tied && (!far || n == "en") => "z",
        "plus" if n == "en" && last == "de" => "z",
        "plus" | "moins" if !far => "z",
        "pas" if n == "encore" => "z",
        "suis" if ["en", "un", "une", "à", "allé", "allée", "ici", "arrivé", "arrivée", "autumn"].contains(&n) => "z",
        "êtes" | "sommes" if n == "en" || n == "à" => "z",
        "temps" if n == "en" && last == "de" => "z",
        "jeux" if n.starts_with("olympi") => "z",
        "est" if last != "l" => "t",
        "sont" | "ont" | "tout" | "quand" | "vingt" | "grand" | "petit" => "t",
        "saint" if hyphen => "t",
        "dont" | "comment" if ["il", "ils", "elle", "elles", "on", "allez", "un", "une"].contains(&n) && (w == "dont" || n == "allez") => "t",
        "cent" if last != "pour" && !counts(n) => "t",
        // "Le son est", "ce ton est".
        "mon" | "ton" | "son" if !["le", "un", "ce", "du", "au", "de", "l"].contains(&last) => "n",
        "un" | "aucun" if n != "à" => "n",
        "on" | "en" if !tied => "n",
        "rien" if n == "à" || n == "en" => "n",
        "bien" if ["ert", "é", "és", "ée", "ées", "entendu", "emment", "écrit"].iter().any(|e| n.ends_with(e)) || n == "autre" => "n",
        "bon" | "certain" | "ancien" | "prochain" | "plein" | "moyen" if !far && n != "entre" => {
            // These ones lose the nasal vowel.
            let open = me.sounds.trim_end_matches('\u{303}');
            return Some(format!("{open}n"));
        }
        "premier" | "dernier" | "léger" if !far && n != "entre" => return Some(format!("{}ɛʁ", me.sounds.trim_end_matches('e'))),
        _ => "",
    };
    (!link.is_empty()).then(|| format!("{}{link}", me.sounds))
}

/// The words with their phonemes, in the letters that Kokoro knows.
pub fn sounds(text: &str) -> Vec<Sound> {
    let mut p = pieces(text);
    // Whoever writes everything in capital letters does not mean an abbreviation.
    let words = p.iter().filter(|p| p.key.chars().filter(|c| c.is_alphabetic()).count() > 1);
    let (caps, all) = words.fold((0, 0), |(caps, all), p| (caps + usize::from(!p.text.contains(char::is_lowercase)), all + 1));
    let loud = caps > 2 && caps * 3 > all * 2;
    for i in 0..p.len() {
        let before = i.checked_sub(1).map_or("", |j| p[j].key.as_str());
        let many = ["ils", "elles"].contains(&before) || (["ne", "se", "n", "s", "les", "nous", "vous"].contains(&before) && i > 1 && ["ils", "elles"].contains(&p[i - 2].key.as_str()));
        p[i].sounds = match p[i].key.is_empty() {
            true => mark(&p[i].text).to_string(),
            false => alone(p[i].text.trim_end_matches(['-', '\u{2010}', '\u{2011}']), &p[i].key, many, loud),
        };
    }
    for i in 0..p.len() {
        if p[i].key.is_empty() {
            continue;
        }
        if let Some(sounds) = linked(&p, i) {
            p[i].sounds = sounds;
        }
        // At the beginning, Kokoro says "à un".
        if p[i].key == "un" && p[i].sounds == KNOWN["un"] && i.checked_sub(1).is_none_or(|j| p[j].key.is_empty()) {
            p[i].sounds = "ɛ̃".into();
        }
        let next = p.get(i + 1).filter(|n| !n.key.is_empty()).map(|n| n.sounds.starts_with(|c| "pbtdkɡfvszʃʒmnɲlʁʧʤ".contains(c)));
        // "Quatre jours" has an "e" between so many consonants.
        let s: Vec<char> = p[i].sounds.chars().rev().take(2).collect();
        let hard = matches!(s[..], ['ʁ' | 'l', a] if "pbtdkɡfv".contains(a)) || matches!(s[..], ['k', 's']);
        if hard && p[i].key.ends_with(['e', 's']) && next == Some(true) {
            p[i].sounds.push('ə');
        }
        // Small words are stressed where the voice stops, and behind a verb.
        let tied = i > 0 && p[i - 1].tie == Some('-');
        let small = UNSTRESSED.contains(p[i].key.as_str()) && next.is_some() && !tied;
        if p[i].tie.is_none() && !small {
            p[i].sounds = stressed(&p[i].sounds);
        }
    }
    p.into_iter().map(|p| Sound { text: p.text, phonemes: p.sounds, whitespace: p.space }).collect()
}

const ONES: [&str; 20] = [
    "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "dix-sept", "dix-huit", "dix-neuf",
];
const TENS: [&str; 10] = ["", "dix", "vingt", "trente", "quarante", "cinquante", "soixante", "soixante", "quatre-vingt", "quatre-vingt"];

/// A whole number in words.
fn number(n: u64) -> String {
    let small = |n: u64| ONES.get(n as usize).copied().unwrap_or_default();
    match n {
        0..20 => small(n).to_string(),
        20..100 => {
            let (tens, rest) = (TENS[(n / 10) as usize], if n / 10 == 7 || n / 10 == 9 { n % 20 } else { n % 10 });
            match rest {
                0 if n == 80 => "quatre-vingts".to_string(),
                0 => tens.to_string(),
                1 | 11 if n < 80 => format!("{tens} et {}", small(rest)),
                _ => format!("{tens}-{}", small(rest)),
            }
        }
        100..1000 => {
            let many = if n < 200 { "cent".to_string() } else { format!("{} cent", small(n / 100)) };
            match n % 100 {
                0 if n >= 200 => format!("{many}s"),
                0 => many,
                rest => format!("{many} {}", number(rest)),
            }
        }
        1000..1_000_000 => {
            // "Quatre-vingt mille" has no "s".
            let many = if n < 2000 { "mille".to_string() } else { format!("{} mille", bare(number(n / 1000))) };
            if n % 1000 == 0 { many } else { format!("{many} {}", number(n % 1000)) }
        }
        _ => {
            let (size, name) = [(1_000_000_000_000_000_000, "trillion"), (1_000_000_000_000_000, "billiard"), (1_000_000_000_000, "billion"), (1_000_000_000, "milliard"), (1_000_000, "million")]
                .into_iter()
                .find(|(size, _)| n >= *size)
                .unwrap_or((1_000_000, "million"));
            let many = format!("{} {name}{}", number(n / size), if n / size > 1 { "s" } else { "" });
            if n % size == 0 { many } else { format!("{many} {}", number(n % size)) }
        }
    }
}

/// "Deux cents" and "quatre-vingts" lose their "s" when something follows.
fn bare(n: String) -> String {
    if n.ends_with("cents") || n.ends_with("vingts") { n[..n.len() - 1].to_string() } else { n }
}

/// "Vingt et une" heures.
fn feminine(n: String) -> String {
    if n == "un" || n.ends_with(" un") || n.ends_with("-un") { n + "e" } else { n }
}

/// "Troisième"
fn ordinal(n: u64) -> String {
    if n == 1 {
        return "premier".into();
    }
    let n = bare(number(n));
    let n = n.strip_suffix('s').filter(|n| n.ends_with("ion") || n.ends_with("iard")).unwrap_or(&n);
    match n {
        n if n.ends_with("cinq") => format!("{n}uième"),
        n if n.ends_with("neuf") => format!("{}vième", &n[..n.len() - 1]),
        n => format!("{}ième", n.strip_suffix('e').unwrap_or(n)),
    }
}

/// Digits of any length, with zeros at the beginning.
fn digits(s: &str) -> String {
    let zeros = s.len() - s.trim_start_matches('0').len();
    let rest = &s[zeros..];
    let mut out = vec!["zéro".to_string(); if rest.is_empty() { zeros.max(1) } else { zeros }];
    match rest.parse::<u64>() {
        Ok(n) if rest.len() <= 12 => out.push(number(n)),
        _ => out.extend(rest.bytes().filter(u8::is_ascii_digit).map(|d| number(u64::from(d - b'0')))),
    }
    out.join(" ")
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// A number as it is written: "3,5", "1.200" or "10.0.2".
#[derive(Clone, Debug, PartialEq)]
struct Number {
    said: String,
    /// One, or less than two: what follows is in the singular.
    single: bool,
}

fn parse(s: &str, version: bool) -> Option<Number> {
    let (minus, s) = match s.strip_prefix(['-', '\u{2212}', '+']) {
        Some(rest) => (if s.starts_with('+') { "plus " } else { "moins " }, rest),
        None => ("", s),
    };
    if !s.starts_with(|c: char| c.is_ascii_digit()) || !s.ends_with(|c: char| c.is_ascii_digit()) || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b',') || s.len() > 40 {
        return None;
    }
    let whole = |s: &str| Number { said: format!("{minus}{}", digits(s)), single: matches!(s.trim_start_matches('0'), "" | "1") };
    let parts: Vec<&str> = s.split(['.', ',']).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let [first, rest @ ..] = &parts[..] else { return None };
    let groups = rest.iter().all(|p| p.len() == 3) && first.len() <= 3 && !first.starts_with('0');
    let comma = s.contains(',');
    match rest {
        // Nobody can write down the millions of a telephone number.
        [] if minus.is_empty() && s.len() == 10 && s.starts_with('0') => Some(Number { said: pairs(s), single: false }),
        [] if minus == "plus " && s.len() >= 9 => {
            let home = s.strip_prefix("33").filter(|n| n.len() == 9);
            Some(Number { said: home.map_or_else(|| format!("plus {}", behind_comma(s)), |n| format!("plus trente-trois, {}, {}", digits(&n[..1]), pairs(&n[1..]))), single: false })
        }
        [] => Some(whole(s)),
        _ if comma && !version && !s.contains('.') && crate::spoken::lakhs(&parts) => Some(whole(&parts.concat())),
        // "1.200" and "1,234,567" are whole numbers, "10.0.2" is a version.
        _ if groups && !version && (rest.len() > 1 || !comma) => Some(whole(&parts.concat())),
        [.., last] if rest.len() > 1 && comma && s.contains('.') && s.rfind([',', '.']) != s.find([',', '.']) && !version => {
            // "1.234,50"
            let before = parts[..parts.len() - 1].concat();
            Some(Number { said: format!("{} virgule {}", whole(&before).said, behind_comma(last)), single: before == "1" || before == "0" })
        }
        [part] => Some(Number { said: format!("{} {} {}", whole(first).said, if version { "point" } else { "virgule" }, behind_comma(part)), single: matches!(*first, "0" | "1") }),
        _ => Some(Number { said: format!("{minus}{}", parts.iter().map(|p| digits(p)).collect::<Vec<_>>().join(if comma { ", " } else { " point " })), single: false }),
    }
}

/// "061234": two digits at a time.
fn pairs(s: &str) -> String {
    (0..s.len()).step_by(2).filter_map(|i| s.get(i..i + 2)).map(digits).collect::<Vec<_>>().join(", ")
}

/// "3,14" is "trois virgule quatorze", and longer ones are read digit by digit.
fn behind_comma(s: &str) -> String {
    if s.len() <= 3 { digits(s) } else { s.bytes().map(|b| number(u64::from(b.saturating_sub(b'0')))).collect::<Vec<_>>().join(" ") }
}

/// What stands behind a number: as it is written, for one, for several, and
/// whether one says "une".
const UNITS: &[(&str, &str, &str, bool)] = &[
    ("km/h", "kilomètre heure", "kilomètres heure", false), ("m/s", "mètre par seconde", "mètres par seconde", false), ("km", "kilomètre", "kilomètres", false), ("m", "mètre", "mètres", false),
    ("dm", "décimètre", "décimètres", false), ("cm", "centimètre", "centimètres", false), ("mm", "millimètre", "millimètres", false), ("µm", "micromètre", "micromètres", false), ("nm", "nanomètre", "nanomètres", false),
    ("m²", "mètre carré", "mètres carrés", false), ("m2", "mètre carré", "mètres carrés", false), ("km²", "kilomètre carré", "kilomètres carrés", false), ("cm²", "centimètre carré", "centimètres carrés", false),
    ("m³", "mètre cube", "mètres cubes", false), ("m3", "mètre cube", "mètres cubes", false), ("ha", "hectare", "hectares", false), ("mph", "mile par heure", "miles par heure", false),
    ("ft", "pied", "pieds", false), ("mi", "mile", "miles", false), ("kg", "kilo", "kilos", false), ("g", "gramme", "grammes", false), ("mg", "milligramme", "milligrammes", false), ("t", "tonne", "tonnes", true),
    ("lb", "livre", "livres", true), ("lbs", "livre", "livres", true), ("oz", "once", "onces", true), ("l", "litre", "litres", false), ("L", "litre", "litres", false), ("dl", "décilitre", "décilitres", false),
    ("cl", "centilitre", "centilitres", false), ("cL", "centilitre", "centilitres", false), ("ml", "millilitre", "millilitres", false), ("mL", "millilitre", "millilitres", false),
    ("Ko", "kilo-octet", "kilo-octets", false), ("ko", "kilo-octet", "kilo-octets", false), ("KB", "kilo-octet", "kilo-octets", false), ("kB", "kilo-octet", "kilo-octets", false),
    ("Mo", "mégaoctet", "mégaoctets", false), ("MB", "mégaoctet", "mégaoctets", false), ("Go", "gigaoctet", "gigaoctets", false), ("GB", "gigaoctet", "gigaoctets", false),
    ("To", "téraoctet", "téraoctets", false), ("TB", "téraoctet", "téraoctets", false), ("Mo/s", "mégaoctet par seconde", "mégaoctets par seconde", false), ("MB/s", "mégaoctet par seconde", "mégaoctets par seconde", false),
    ("Mbps", "mégabit par seconde", "mégabits par seconde", false), ("Mb/s", "mégabit par seconde", "mégabits par seconde", false), ("Mbit/s", "mégabit par seconde", "mégabits par seconde", false),
    ("Gbps", "gigabit par seconde", "gigabits par seconde", false), ("Gb/s", "gigabit par seconde", "gigabits par seconde", false), ("ms", "milliseconde", "millisecondes", true), ("s", "seconde", "secondes", true),
    ("sec", "seconde", "secondes", true), ("min", "minute", "minutes", true), ("mn", "minute", "minutes", true), ("mins", "minute", "minutes", true), ("h", "heure", "heures", true), ("hrs", "heure", "heures", true),
    ("j", "jour", "jours", false), ("Hz", "hertz", "hertz", false), ("kHz", "kilohertz", "kilohertz", false), ("MHz", "mégahertz", "mégahertz", false), ("GHz", "gigahertz", "gigahertz", false),
    ("W", "watt", "watts", false), ("kW", "kilowatt", "kilowatts", false), ("MW", "mégawatt", "mégawatts", false), ("kWh", "kilowattheure", "kilowattheures", false), ("V", "volt", "volts", false),
    ("mAh", "milliampère heure", "milliampères heure", false), ("kcal", "kilocalorie", "kilocalories", true), ("dB", "décibel", "décibels", false), ("hPa", "hectopascal", "hectopascals", false),
    ("px", "pixel", "pixels", false), ("fps", "image par seconde", "images par seconde", true), ("ips", "image par seconde", "images par seconde", true), ("dpi", "point par pouce", "points par pouce", false),
    ("°", "degré", "degrés", false), ("°C", "degré", "degrés", false), ("ºC", "degré", "degrés", false), ("℃", "degré", "degrés", false), ("°F", "degré Fahrenheit", "degrés Fahrenheit", false),
    ("%", "pour cent", "pour cent", false), ("‰", "pour mille", "pour mille", false), ("x", "fois", "fois", true), ("×", "fois", "fois", true),
];

/// Money: the sign, for one, for several, the small coins, and "une".
const MONEY: &[(&str, &str, &str, &str, bool)] = &[
    ("€", "euro", "euros", "centimes", false), ("$", "dollar", "dollars", "cents", false), ("£", "livre", "livres", "pence", true), ("₹", "roupie", "roupies", "paisas", true), ("¥", "yen", "yens", "", false),
    ("EUR", "euro", "euros", "centimes", false), ("USD", "dollar", "dollars", "cents", false), ("GBP", "livre", "livres", "pence", true), ("INR", "roupie", "roupies", "paisas", true),
    ("CHF", "franc suisse", "francs suisses", "centimes", false), ("CAD", "dollar canadien", "dollars canadiens", "cents", false), ("₿", "bitcoin", "bitcoins", "", false),
];

const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// Short forms: how they are written without the last dot, what is said, and
/// whether the dot always belongs to them.
const SHORT: &[(&str, &str, bool)] = &[
    ("M", "monsieur", true), ("MM", "messieurs", true), ("Mme", "madame", true), ("Mmes", "mesdames", true), ("Mlle", "mademoiselle", true), ("Dr", "docteur", true), ("Pr", "professeur", true), ("Me", "maître", true),
    ("St", "saint", true), ("Ste", "sainte", true), ("etc", "et cetera", false), ("ex", "exemple", true), ("env", "environ", true), ("n°", "numéro", true), ("N°", "numéro", true),
    ("nº", "numéro", true), ("no", "numéro", true), ("tél", "téléphone", true), ("Tél", "téléphone", true), ("bd", "boulevard", true), ("Bd", "boulevard", true), ("av", "avenue", true), ("cf", "voir", true),
    ("Cf", "voir", true), ("vs", "contre", true), ("svp", "s'il vous plaît", false), ("SVP", "s'il vous plaît", false), ("stp", "s'il te plaît", false), ("STP", "s'il te plaît", false), ("rdv", "rendez-vous", false),
    ("RDV", "rendez-vous", false), ("max", "maximum", true), ("min", "minimum", true), ("approx", "environ", true), ("c.-à-d", "c'est-à-dire", true), ("càd", "c'est-à-dire", true), ("J.-C", "Jésus-Christ", true),
    ("JC", "Jésus-Christ", true), ("mn", "minutes", true), ("km", "kilomètres", false), ("kg", "kilos", false), ("km/h", "kilomètres heure", false), ("Go", "gigaoctets", false), ("GB", "gigaoctets", false),
    ("Mo", "mégaoctets", false), ("MB", "mégaoctets", false), ("°C", "degrés", false), ("°", "degrés", false), ("24/7", "vingt-quatre heures sur vingt-quatre", false), ("24h/24", "vingt-quatre heures sur vingt-quatre", false),
    ("7j/7", "sept jours sur sept", false), ("et/ou", "et ou", false), ("&", "et", false), ("+", "plus", false), ("=", "égale", false), ("@", "arobase", false), ("%", "pour cent", false), ("×", "fois", false),
    ("÷", "divisé par", false), ("€", "euros", false), ("$", "dollars", false), ("£", "livres", false), ("₹", "roupies", false), ("±", "plus ou moins", false), ("≈", "environ", false), ("≤", "inférieur ou égal à", false),
    ("≥", "supérieur ou égal à", false), ("<", "inférieur à", false), ("§", "paragraphe", false), ("#", "dièse", false),
];

/// "janv." and the like, near a number.
const MONTHS_SHORT: &[(&str, usize)] = &[
    ("janv", 0), ("jan", 0), ("févr", 1), ("fév", 1), ("mar", 2), ("avr", 3), ("juil", 6), ("sept", 8), ("sep", 8), ("oct", 9), ("nov", 10), ("déc", 11),
];

/// Nouns after which "1" is "une", next to those with a typical end.
const FEMININE: &str = " heure minute seconde semaine année fois personne page vidéo chanson fenêtre tâche photo erreur tonne journée nuit place étoile ligne touche alarme étape idée application réponse \
    voiture maison porte clé carte liste partie image tasse cuillère pièce ville rue route langue lettre note règle phrase chose femme fille amie équipe source mise recherche carotte pomme piste copie ";

fn is_feminine(noun: &str) -> bool {
    let noun = noun.to_lowercase();
    let one = noun.strip_suffix('s').unwrap_or(&noun);
    among(FEMININE, one) || ["tion", "sion", "ette", "ance", "ence", "ille", "elle"].iter().any(|e| one.ends_with(e)) && !noun.is_empty()
}

/// Hours and minutes.
fn clock(h: u64, m: u64) -> String {
    let hours = format!("{} heure{}", feminine(number(h)), if h > 1 { "s" } else { "" });
    if m == 0 { hours } else { format!("{hours} {}", feminine(number(m))) }
}

/// "16h30", "4:30" and "1:02:03", with what follows, if that is "PM". Returns
/// also whether the next word was needed.
fn time(w: &str, next: &str) -> Option<(String, bool)> {
    let half = |s: &str| match s.to_lowercase().replace('.', "").as_str() {
        "am" => Some(false),
        "pm" => Some(true),
        _ => None,
    };
    let digits = w.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '.');
    let (body, joined) = match half(&w[digits.len()..]) {
        Some(pm) => (digits, Some(pm)),
        None => (w, None),
    };
    let low = body.to_lowercase();
    let mut parts = low.split([':', 'h']);
    let (h, m, s) = (parts.next()?, parts.next().unwrap_or(""), parts.next());
    let half = joined.or_else(|| half(next));
    let used = joined.is_none() && half.is_some();
    if !is_digits(h) || h.len() > 2 || parts.next().is_some() || (m.is_empty() && half.is_none() && !low.ends_with('h')) {
        return None;
    }
    let (hour, minute): (u64, u64) = (h.parse().ok()?, if m.is_empty() { 0 } else { m.trim_end_matches("min").parse().ok()? });
    if let Some(s) = s {
        let s: u64 = s.parse().ok()?;
        let some = |n: u64, name: &str| if n == 0 { String::new() } else { format!(" {} {name}{}", feminine(number(n)), if n > 1 { "s" } else { "" }) };
        return Some((format!("{}{}{}", clock(hour, 0), some(minute, "minute"), some(s, "seconde")), false));
    }
    if minute > 59 || hour > 99 || (low.contains(':') && (m.len() != 2 || hour > 24)) {
        return None;
    }
    match half {
        Some(true) if hour == 12 && minute == 0 => Some(("midi".into(), used)),
        Some(false) if hour == 12 => Some((if minute == 0 { "minuit".into() } else { format!("minuit {}", feminine(number(minute))) }, used)),
        Some(true) if hour < 12 => Some((clock(hour + 12, minute), used)),
        Some(_) => Some((clock(hour, minute), used)),
        None => Some((clock(hour, minute), false)),
    }
}

fn day(d: u64) -> String {
    if d == 1 { "premier".into() } else { number(d) }
}

/// "27/12/2026", "2026-12-27", and after "le" also "27/12".
fn date(w: &str, last: &str) -> Option<String> {
    let parts: Vec<&str> = w.split(['/', '-', '.']).collect();
    if !parts.iter().all(|p| is_digits(p) && p.len() <= 4) {
        return None;
    }
    let n: Vec<u64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    let (d, m, y) = match n[..] {
        [y, m, d] if parts[0].len() == 4 => (d, m, Some(y)),
        [d, m, y] if (parts[2].len() == 4 || (w.contains('/') && parts[2].len() == 2)) && m <= 12 => (d, m, Some(y)),
        [m, d, y] if parts[2].len() == 4 => (d, m, Some(y)),
        [d, m] if w.contains('/') && !["1/2", "1/3", "2/3", "1/4", "3/4"].contains(&w) && (["le", "du", "au", "Le", "Du", "Au", "depuis"].contains(&last) || parts[1].starts_with('0')) => (d, m, None),
        _ => return None,
    };
    let month = MONTHS.get((m as usize).checked_sub(1)?)?;
    (1..=31).contains(&d).then(|| format!("{} {month}{}", day(d), y.map_or(String::new(), |y| format!(" {}", number(y)))))
}

/// "XIV", if it is written as the Romans did.
fn roman(s: &str) -> Option<u64> {
    const SIGNS: [(u64, &str); 7] = [(50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let (mut rest, mut n) = (s, 0);
    for (value, sign) in SIGNS {
        for _ in 0..if matches!(value, 10 | 1) { 3 } else { 1 } {
            let Some(r) = rest.strip_prefix(sign) else { break };
            (rest, n) = (r, n + value);
        }
    }
    (rest.is_empty() && n > 0).then_some(n)
}

/// "3e", "21ème", "1re", "XXIe"
fn rank(w: &str, next: &str) -> Option<String> {
    let at = w.find(|c: char| c.is_ascii_lowercase() || c == 'è')?;
    let (n, end) = w.split_at(at);
    // "Les" is not the 50th.
    let century = ["siècle", "siècles", "arrondissement", "République"].contains(&next);
    let n: u64 = if is_digits(n) && n.len() < 7 { n.parse().ok()? } else { roman(n).filter(|_| n.len() > 1 || century || end == "er")? };
    match end {
        "er" if n == 1 => Some("premier".into()),
        "ers" if n == 1 => Some("premiers".into()),
        "re" | "ère" | "ere" if n == 1 => Some("première".into()),
        "nd" if n == 2 => Some("second".into()),
        "nde" if n == 2 => Some("seconde".into()),
        "e" | "è" | "ème" | "eme" | "ième" | "ieme" if n > 0 => Some(ordinal(n)),
        "es" | "èmes" | "emes" | "ièmes" if n > 1 => Some(ordinal(n) + "s"),
        _ => None,
    }
}

/// "$12,345", "1,234.56 $" and "₹1,00,000" have commas between the thousands, but
/// "1,234 €" and "$1,5 million" are decimal. `first`: the sign is before the number.
fn without_groups(n: &str, first: bool) -> String {
    let (whole, dot) = n.trim_start_matches(['-', '\u{2212}', '+']).split_once('.').map_or_else(|| (n.trim_start_matches(['-', '\u{2212}', '+']), false), |(whole, _)| (whole, true));
    let groups: Vec<&str> = whole.split(',').collect();
    let three = groups.len() > 1 && (1..4).contains(&groups[0].len()) && !whole.starts_with('0') && groups[1..].iter().all(|g| g.len() == 3);
    if (three && (first || dot)) || crate::spoken::lakhs(&groups) { n.replace(',', "") } else { n.to_string() }
}

/// "5M" and "5 M€": what the letters between a number and its money mean.
fn scale(s: &str) -> Option<&'static str> {
    match s.trim_end_matches('+') {
        "M" => Some("millions"),
        "B" | "Md" => Some("milliards"),
        "K" | "k" => Some("mille"),
        _ => None,
    }
}

/// "M€" and "k$"
fn scaled_money(s: &str) -> Option<(&'static str, &'static str)> {
    MONEY.iter().find_map(|m| Some((scale(s.strip_suffix(m.0)?)?, m.0)))
}

/// "Cinq millions d'euros"
fn millions(n: &str, name: &str, sign: &str, first: bool) -> Option<String> {
    let (_, _, many, _, _) = MONEY.iter().find(|m| m.0 == sign)?;
    let n = parse(&without_groups(n, first), false)?;
    if name == "mille" {
        return Some(if n.said == "un" { format!("mille {many}") } else { format!("{} mille {many}", bare(n.said)) });
    }
    let name = if n.single { name.trim_end_matches('s').to_string() } else { format!("{}s", name.trim_end_matches('s')) };
    Some(format!("{} {name} {}{many}", n.said, if many.starts_with(['e', 'y']) { "d'" } else { "de " }))
}

/// "$20-$30", "20€-30€" and "$5-10M", and whether the next word belongs to it.
fn price_span(w: &str, next: &str) -> Option<(String, usize)> {
    let (w, per) = w.split_once('/').map_or((w, ""), |(w, per)| (w, per));
    let (a, b) = w.split_once(['-', '\u{2013}'])?;
    let split = |s: &'_ str| MONEY.iter().find_map(|m| s.strip_prefix(m.0).map(|n| (m.0, n.to_string(), true)).or_else(|| s.strip_suffix(m.0).map(|n| (m.0, n.to_string(), false))));
    let (x, y) = (split(a), split(b));
    let (sign, _, first) = x.clone().or_else(|| y.clone())?;
    let (x, y) = (x.unwrap_or((sign, a.into(), first)), y.unwrap_or((sign, b.into(), first)));
    let say = |(sign, n, first): &(&str, String, bool)| {
        let (n, tail) = n.split_at(n.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1));
        if tail.is_empty() { price(n, sign, *first) } else { millions(n, scale(tail)?, sign, *first) }
    };
    // "$1-2 million"
    let large = ["million", "millions", "milliard", "milliards"].contains(&next);
    let second = if large { millions(&y.1, next, y.0, y.2)? } else { say(&y)? };
    let head = parse(&without_groups(&x.1, x.2), false).filter(|_| x.0 == y.0 && (large || x.1.rsplit_once([',', '.']).is_none_or(|(_, p)| p.len() != 2)));
    let head = match head { Some(n) if MONEY.iter().any(|m| m.0 == x.0 && m.4) => feminine(n.said), Some(n) => n.said, None => say(&x)? };
    Some((format!("{head} à {second}{}", if per.is_empty() { String::new() } else { format!(" par {per}") }), usize::from(large)))
}

/// The amount and its money. "4,50" is "quatre euros cinquante".
fn price(n: &str, sign: &str, first: bool) -> Option<String> {
    let (_, one, many, coins, she) = MONEY.iter().find(|m| m.0 == sign)?;
    let n = without_groups(n, first);
    let n = n.as_str();
    let all = parse(n, false)?;
    let (whole, part) = n.rsplit_once([',', '.']).filter(|(_, p)| p.len() == 2 && !coins.is_empty()).unwrap_or((n, ""));
    let gender = |s: String| if *she { feminine(s) } else { s };
    if part.is_empty() {
        let of = if all.said.ends_with("million") || all.said.ends_with("millions") || all.said.ends_with("milliard") || all.said.ends_with("milliards") { "d'" } else { "" };
        let of = if of.is_empty() || one.starts_with(['e', 'y']) { of } else { "de " };
        return Some(format!("{} {of}{}", gender(all.said.clone()), if all.single { one } else { many }));
    }
    let head = parse(whole, false)?;
    let coin: u64 = part.parse().ok()?;
    let coins = if coin == 1 { coins.trim_end_matches('s') } else { coins };
    Some(match (whole.trim_start_matches('0').is_empty(), coin) {
        (_, 0) => format!("{} {}", gender(head.said), if head.single { one } else { many }),
        (true, _) => format!("{} {coins}", number(coin)),
        _ => format!("{} {} {}", gender(head.said), if head.single { one } else { many }, number(coin)),
    })
}

/// A number with what is measured.
fn measure(n: &str, sign: &str) -> Option<String> {
    let (_, one, many, she) = UNITS.iter().find(|u| u.0 == sign)?;
    let n = parse(n, false)?;
    Some(format!("{} {}", if *she { feminine(n.said) } else { n.said }, if n.single { one } else { many }))
}

/// Letters and digits that belong together: "MP3", "COVID-19", "4K".
fn mixed(w: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if run.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        let word = std::mem::take(run);
        match is_digits(&word) {
            true => *out += &digits(&word),
            // "1080p"
            false if word.chars().count() == 1 && !out.is_empty() => *out += &word.to_uppercase(),
            false => *out += &word,
        }
    };
    for c in w.chars() {
        if run.chars().next_back().is_some_and(|l| l.is_ascii_digit() != c.is_ascii_digit()) || c == '-' {
            flush(&mut run, &mut out);
        }
        if c != '-' {
            run.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// "youtube.com" and "rapport.pdf", also after "https://" or with folders.
fn address(w: &str) -> Option<String> {
    let site = w.split_once("://").map(|(_, rest)| rest).or_else(|| w.starts_with("www.").then_some(w));
    let name = match site {
        Some(s) => s.trim_start_matches("www.").split(['/', '?', '#']).next().unwrap_or_default(),
        None if w.contains('\\') => w.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default(),
        None if w.matches('/').count() > 1 && !w.starts_with(|c: char| c.is_ascii_digit()) => w.trim_end_matches('/').rsplit('/').next().unwrap_or_default(),
        None => w.split('/').next().unwrap_or_default(),
    };
    let (user, name) = match name.rsplit_once('@') {
        Some((user, name)) if !user.is_empty() => (Some(user), name),
        _ => (None, name),
    };
    let parts: Vec<&str> = name.split('.').filter(|p| !p.is_empty()).collect();
    let named = parts.len() > 1 && parts.iter().any(|p| p.chars().count() > 1) && parts.last().is_some_and(|p| p.len() < 7 && p.starts_with(char::is_alphabetic) && p.chars().all(char::is_alphanumeric));
    if !named && user.is_none() && site.is_none() && !w.contains('\\') && !(w.contains('/') && !name.contains('/') && w.matches('/').count() > 1) {
        return None;
    }
    // "fin.Ensuite" is only a missing space.
    if site.is_none() && user.is_none() && parts.last().is_some_and(|p| p.starts_with(char::is_uppercase) && p.contains(char::is_lowercase)) {
        return Some(parts.join(". "));
    }
    let say = |parts: Vec<&str>, address: bool| {
        let last = parts.len().saturating_sub(1);
        let one = |(i, p): (usize, &&str)| match *p {
            "com" | "org" | "net" | "info" | "gouv" | "app" | "zip" | "page" | "store" | "web" | "shop" | "news" => p.to_string(),
            p if address && i == last && i > 0 && p.len() < 6 => mixed(&p.to_uppercase()),
            p => mixed(p),
        };
        parts.iter().enumerate().map(one).collect::<Vec<_>>().join(" point ")
    };
    let name = say(parts, named);
    Some(match user {
        Some(user) => format!("{} arobase {name}", say(user.split('.').filter(|p| !p.is_empty()).collect(), false)),
        None => name,
    })
}

/// One word as it is said, and how many of the next ones that includes.
fn word(w: &str, next: &str, after: &str, last: &str) -> (String, usize) {
    if w.is_empty() {
        return (String::new(), 0);
    }
    let version = ["version", "Version", "Windows", "Android", "iOS", "Python", "v", "macOS", "GPT", "Bluetooth", "USB", "HDMI"].contains(&last) || last.ends_with("GPT");
    let near = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    if let Some((_, long, _)) = SHORT.iter().find(|s| s.0 == w && !(s.0 == "min" && near(last))) {
        // "5 - 3 = 2" and "a < b", but no sign alone.
        return (long.to_string(), 0);
    }
    // The first half of "C:\\Program Files\\..."
    if w.contains(":\\") && next.contains('\\') {
        return (String::new(), 0);
    }
    if let Some((said, used)) = time(w, next) {
        return (said, usize::from(used));
    }
    if let Some(said) = price_span(w, next) {
        return said;
    }
    // "9h-17h" and "3-5"
    if let Some((a, b)) = w.split_once(['-', '\u{2013}', '\u{2192}']).filter(|(a, b)| near(a) && near(b)) {
        if let Some(d) = date(w, last) {
            return (d, 0);
        }
        if let (Some((a, _)), Some((b, used))) = (time(a, ""), time(b, next)) {
            return (format!("{a} à {b}"), usize::from(used));
        }
        if let Some(a) = parse(a, false) {
            let (b, used) = word(b, next, after, "");
            return (format!("{} à {b}", a.said), used);
        }
    }
    if let Some(d) = date(w, last) {
        return (d, 0);
    }
    if let Some((a, b)) = w.split_once('/').filter(|(a, b)| is_digits(a) && is_digits(b)) {
        let said = match (a, b) {
            ("1", "2") => "un demi".into(),
            ("1", "3") => "un tiers".into(),
            ("2", "3") => "deux tiers".into(),
            ("1", "4") => "un quart".into(),
            ("3", "4") => "trois quarts".into(),
            _ => format!("{} sur {}", digits(a), digits(b)),
        };
        return (said, 0);
    }
    if let Some((a, b)) = w.split_once(['x', '×']).filter(|(a, b)| is_digits(a) && is_digits(b)) {
        return (format!("{} par {}", digits(a), digits(b)), 0);
    }
    // "-$500" and "€-20"
    let sign_after = |s: &str| MONEY.iter().find_map(|m| s.strip_prefix(m.0)).is_some_and(near);
    let below = w.strip_prefix(['-', '\u{2212}']).filter(|n| sign_after(n)).map(String::from);
    if let Some(n) = below.or_else(|| w.strip_prefix(['$', '€', '£', '₹', '¥'])?.strip_prefix(['-', '\u{2212}']).filter(|n| near(n)).map(|n| w.chars().take(1).collect::<String>() + n)) {
        let (said, used) = word(&n, next, after, last);
        return (format!("moins {said}"), used);
    }
    // "2€50"
    if let Some((a, b)) = w.split_once('€').filter(|(a, b)| is_digits(a) && is_digits(b) && b.len() == 2) {
        return (price(&format!("{a},{b}"), "€", false).unwrap_or_default(), 0);
    }
    // Money: "12,50 €", "12€", "$12", "$2 million".
    let sign_first = MONEY.iter().find_map(|m| w.strip_prefix(m.0).filter(|n| near(n)).map(|n| (m.0, n)));
    let digits_end = w.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1);
    let (n, tail) = w.split_at(digits_end);
    let million = |s: &str| matches!(s, "million" | "millions" | "milliard" | "milliards");
    if let Some((sign, n)) = sign_first {
        if let Some(said) = million(next).then(|| millions(n, next, sign, true)).flatten() {
            return (said, 1);
        }
        let (n, tail) = n.split_at(n.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1));
        let (large, per) = tail.split_once('/').unwrap_or((tail, ""));
        if let Some(said) = scale(large).map_or_else(|| price(n, sign, true), |name| millions(n, name, sign, true)) {
            return (if per.is_empty() { said } else { format!("{said} par {per}") }, 0);
        }
    }
    if let Some(n0) = parse(n, version) {
        let (sign, per) = if UNITS.iter().any(|u| u.0 == tail) { (tail, None) } else { tail.split_once('/').map_or((tail, None), |(s, p)| (s, Some(p))) };
        let with = |said: String, per: Option<&str>| match per {
            Some("h") => said + " par heure",
            Some(p) if !p.is_empty() => format!("{said} par {p}"),
            _ => said,
        };
        if tail.is_empty() {
            let (sign, per) = if UNITS.iter().any(|u| u.0 == next) { (next, None) } else { next.split_once('/').map_or((next, None), |(s, p)| (s, Some(p))) };
            if let Some(said) = price(n, sign, false).or_else(|| measure(n, sign)).or_else(|| scaled_money(sign).and_then(|(name, sign)| millions(n, name, sign, false))) {
                return (with(said, per), 1);
            }
            if million(next) && let Some(said) = millions(n, next, after, false) {
                return (said, 2);
            }
            // "1 janvier"
            if n == "1" && MONTHS.contains(&next.to_lowercase().as_str()) {
                return ("premier".into(), 0);
            }
            return (if is_feminine(next) { feminine(n0.said) } else { n0.said }, 0);
        }
        if let Some(said) = scaled_money(sign).and_then(|(name, sign)| millions(n, name, sign, false)).or_else(|| price(n, sign, false)).or_else(|| measure(n, sign)) {
            return (with(said, per), 0);
        }
        if tail == "+" {
            return (format!("{} plus", n0.said), 0);
        }
    }
    if let Some(said) = rank(w, next) {
        return (said, 0);
    }
    // "Louis XIV"
    if w.len() > 1 || ["chapitre", "partie", "tome", "acte"].contains(&last.to_lowercase().as_str()) {
        let king = ["Louis", "Henri", "Charles", "Napoléon", "François", "Philippe", "Jean", "Paul", "Pie", "Elisabeth", "Élisabeth", "chapitre", "partie", "tome", "acte", "mondiale", "Chapitre", "Partie", "Tome", "Acte"];
        if let Some(n) = roman(w).filter(|_| king.contains(&last)) {
            return (number(n), 0);
        }
    }
    if near(last) && let Some((_, m)) = MONTHS_SHORT.iter().find(|m| m.0 == w.to_lowercase()) {
        return (MONTHS[*m].to_string(), 0);
    }
    if let Some(said) = address(w) {
        return (said, 0);
    }
    if let Some(rest) = w.strip_prefix("n°").or_else(|| w.strip_prefix("N°")).or_else(|| w.strip_prefix('#')) {
        let name = if near(rest) { "numéro" } else { "hashtag" };
        return (format!("{name} {}", word(rest, "", "", "").0), 0);
    }
    if let Some(rest) = w.strip_prefix('@') {
        return (format!("arobase {}", word(rest, "", "", "").0), 0);
    }
    // "U.S.A" and "S.N.C.F"
    if w.contains('.') && w.split('.').all(|p| p.chars().count() < 2) {
        return (w.replace('.', ""), 0);
    }
    // Everything else, letter by letter.
    let all: Vec<char> = w.chars().collect();
    let mut said = String::new();
    for (i, &c) in all.iter().enumerate() {
        match c {
            '²' => said += " au carré ",
            '³' => said += " au cube ",
            c if c.is_alphanumeric() || "'-.,:".contains(c) || ('\u{300}'..='\u{36F}').contains(&c) => said.push(c),
            '&' => said += " et ",
            '+' => said += " plus ",
            '=' => said += " égale ",
            '@' => said += " arobase ",
            '%' => said += " pour cent ",
            '/' if i > 0 && i + 1 < all.len() => said += " ou ",
            '\u{2013}' | '\u{2014}' | '(' | ')' | '[' | ']' if i > 0 && i + 1 < all.len() => said += ", ",
            '|' | '~' | '\\' | '<' | '>' | '\u{2192}' => said.push(' '),
            _ => {}
        }
    }
    let one = |w: &str| if w.contains(|c: char| c.is_ascii_digit()) && !w.contains(['.', ',', ':']) { mixed_text(w) } else { w.to_string() };
    (said.split_whitespace().map(one).collect::<Vec<_>>().join(" "), 0)
}

/// "l'iPhone15" keeps its apostrophe.
fn mixed_text(w: &str) -> String {
    match w.split_once('\'') {
        Some((a, b)) => format!("{a}'{}", mixed(b)),
        None => mixed(w),
    }
}

/// Numbers, units and signs become words.
pub fn spoken(text: &str) -> String {
    // A star between numbers is a sign.
    let mut ready = String::new();
    let inches = text.matches('"').count() % 2 == 1;
    let all: Vec<char> = crate::spoken::signs(text, false).chars().collect();
    for (i, &c) in all.iter().enumerate() {
        let (last, next) = (i.checked_sub(1).and_then(|j| all.get(j)).copied(), all.get(i + 1).copied());
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        let around = |a: Option<char>, b: Option<char>| digit(a) && digit(b);
        ready.push(match c {
            '*' if around(last, next) || (last == Some(' ') && next == Some(' ') && i > 1 && around(all.get(i - 2).copied(), all.get(i + 2).copied())) => '×',
            '\u{2019}' | '\u{2BC}' => '\'',
            c => c,
        });
        if c == '"' && inches && digit(last) {
            ready += "pouces";
        }
    }
    let plain = crate::spoken::plain(&ready.replace("p. ex.", "par exemple"));
    let mut words: Vec<String> = Vec::new();
    let mut open = false;
    for w in plain.split(' ').filter(|w| !w.is_empty()) {
        // "1 234 567" is one number, but "2024 300" is not.
        let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
        let joins = open && digits(w) == 3 && w.is_char_boundary(3);
        match words.last_mut().filter(|_| joins) {
            Some(last) => *last += w,
            None => words.push(w.to_string()),
        }
        let head = w.trim_start_matches(|c: char| !c.is_ascii_digit());
        open = is_digits(head) && (joins || (head.len() <= 3 && !head.starts_with('0')));
    }
    const MARKS: &str = ".,!?;:\u{2026}";
    let bare = |w: &str| w.trim_end_matches(|c: char| MARKS.contains(c) || ")]}".contains(c)).to_string();
    let (mut out, mut i) = (String::new(), 0);
    while i < words.len() {
        let w = &words[i];
        let end = w.trim_end_matches([')', ']', '}', '\'']);
        let closed = end.len() < w.len();
        let start = w.trim_start_matches(['(', '[', '{']);
        if start.len() < w.len() {
            pause(&mut out);
        }
        let core = end.trim_start_matches(['(', '[', '{']).trim_end_matches(|c: char| MARKS.contains(c)).trim_start_matches(|c: char| MARKS.contains(c));
        let mut mark: String = end.chars().rev().take_while(|c| MARKS.contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        let (next, after) = (words.get(i + 1).map(|w| bare(w)).unwrap_or_default(), words.get(i + 2).map(|w| bare(w)).unwrap_or_default());
        // The last dot of "U.S.A." is no end.
        if core.contains('.') && core.split('.').all(|p| p.chars().count() == 1) && (mark.len() > 1 || words.get(i + 1).is_some_and(|w| w.starts_with(char::is_lowercase))) {
            mark = mark.trim_start_matches('.').to_string();
        }
        // What ends with a mark is not joined with the next word.
        let (next, after) = if mark.is_empty() && !closed { (next, after) } else { Default::default() };
        let last = i.checked_sub(1).map_or("", |j| words[j].as_str());
        let number = |s: &str| s.contains(|c: char| c.is_ascii_digit());
        let sums = number(last) && number(&next);
        let (said, used) = match core {
            "-" | "\u{2013}" | "\u{2212}" if sums => ("moins".into(), 0),
            "x" | "X" if sums => ("fois".into(), 0),
            "/" if sums => ("divisé par".into(), 0),
            ">" if sums => ("supérieur à".into(), 0),
            "-" | "\u{2013}" | "\u{2014}" | "|" | ">" | "\u{2192}" | "\u{2022}" | "\u{B7}" => {
                pause(&mut out);
                (String::new(), 0)
            }
            // A single "M" or "St" needs its dot, or a name.
            "M" | "St" | "Me" | "MM" | "ex" | "av" | "no" | "max" | "min" | "mn" | "Pr" | "Ste" | "bd" if !mark.starts_with('.') || (matches!(core, "M" | "Me" | "MM") && words.get(i + 1).is_none_or(|n| !n.starts_with(char::is_uppercase))) => (core.to_string(), 0),
            _ => word(core, &next, &after, &bare(last)),
        };
        // The word that was used up may be the end of the sentence.
        let at = (i + used).min(words.len() - 1);
        if used > 0 {
            mark = words[at].trim_end_matches([')', ']', '}']).chars().rev().take_while(|c| MARKS.contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        }
        // The dot of "M. Dupont" ends no sentence, and that of "etc." only before a
        // capital letter.
        let follows = words.get(at + 1).and_then(|w| w.chars().next());
        let always = SHORT.iter().any(|s| s.0 == core && s.2 && s.1 == said);
        let month = MONTHS_SHORT.iter().any(|m| m.0 == core.to_lowercase()) && MONTHS.contains(&said.as_str());
        if mark == "." && ((always && follows.is_some()) || ((month || core == "etc") && follows.is_some_and(|c| !c.is_uppercase()))) {
            mark.clear();
        }
        if !said.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out += &said;
        }
        // A French mark stands apart: "Ça va ?"
        if out.ends_with(|c: char| c.is_alphanumeric() || c == '\'') {
            out += &mark;
        } else if mark.contains(['!', '?']) && out.ends_with(',') {
            out.pop();
            out += &mark;
        }
        if closed || words[at].ends_with(')') {
            pause(&mut out);
        }
        i = at + 1;
    }
    if out.ends_with(',') {
        out.pop();
    }
    if out.ends_with(char::is_alphanumeric) {
        out.push('.');
    }
    out
}

fn pause(out: &mut String) {
    if out.ends_with(char::is_alphanumeric) {
        out.push(',');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> String {
        sounds(text).into_iter().map(|s| s.phonemes + if s.whitespace { " " } else { "" }).collect()
    }

    fn known_letters() -> HashSet<char> {
        // As in the file `tokens.txt` of the voice.
        ";:,.!?\u{2014}\u{2026} \u{303}abdefijklmnopstuvwyzøœɔɑəɛɡŋɲʁʃʒʤʧɥˈ".chars().collect()
    }

    #[test]
    fn writes_only_letters_of_kokoro() {
        let known = known_letters();
        for (word, sounds) in KNOWN.iter() {
            assert!(!sounds.is_empty() && sounds.chars().all(|c| known.contains(&c)), "{word}: {sounds}");
        }
        for c in RULES.iter().flat_map(|r| r.3.chars()).filter(|c| !"rOE".contains(*c)) {
            assert!(known.contains(&c), "{c}");
        }
    }

    #[test]
    fn reads_by_the_rules() {
        for (written, wanted) in [
            // Letters at the end that are heard, or not.
            ("petit", "pətˈi"), ("beaucoup", "bokˈu"), ("temps", "tˈɑ̃"), ("longtemps", "lɔ̃tˈɑ̃"), ("corps", "kˈɔʁ"), ("avec", "avˈɛk"), ("hiver", "ivˈɛʁ"), ("parler", "paʁlˈe"), ("bus", "bˈys"), ("fils", "fˈis"),
            // Nouns and verbs in "-ent".
            ("moment", "mɔmˈɑ̃"), ("parlent", "pˈaʁl"), ("finissent", "finˈis"), ("content", "kɔ̃tˈɑ̃"), ("évidemment", "evidamˈɑ̃"), ("ils président", "il pʁezˈid"), ("le président", "lə pʁezidˈɑ̃"), ("vient", "vjˈɛ̃"),
            ("étaient", "etˈɛ"), ("expliquent", "ɛksplˈik"),
            // Nasal vowels.
            ("bon", "bˈɔ̃"), ("bonne", "bˈɔn"), ("inutile", "inytˈil"), ("important", "ɛ̃pɔʁtˈɑ̃"), ("chien", "ʃjˈɛ̃"), ("chienne", "ʃjˈɛn"), ("patience", "pasjˈɑ̃s"), ("loin", "lwˈɛ̃"), ("lundi", "lœ̃dˈi"), ("examen", "ɛɡzamˈɛ̃"),
            // Groups of letters.
            ("fille", "fˈij"), ("ville", "vˈil"), ("travail", "tʁavˈaj"), ("feuille", "fˈœj"), ("accueil", "akˈœj"), ("montagne", "mɔ̃tˈaɲ"), ("photo", "fotˈo"), ("guitare", "ɡitˈaʁ"), ("gâteau", "ɡatˈo"), ("nation", "nasjˈɔ̃"),
            ("question", "kɛstjˈɔ̃"), ("technique", "tɛknˈik"), ("voyage", "vwajˈaʒ"), ("exemple", "ɛɡzˈɑ̃pl"), ("excellent", "ɛksɛlˈɑ̃"), ("oublier", "ublijˈe"), ("mangeons", "mɑ̃ʒˈɔ̃"), ("maison", "mɛzˈɔ̃"), ("poisson", "pwasˈɔ̃"),
            ("heureux", "œʁˈø"), ("chose", "ʃˈoz"), ("démocratie", "demɔkʁasˈi"), ("partie", "paʁtˈi"),
            // The "e" that falls silent.
            ("samedi", "samdˈi"), ("vendredi", "vɑ̃dʁədˈi"), ("maintenant", "mɛ̃tnˈɑ̃"), ("regarder", "ʁəɡaʁdˈe"), ("appeler", "aplˈe"), ("atelier", "atəljˈe"),
            // The table.
            ("femme", "fˈam"), ("monsieur", "məsjˈø"), ("eu", "ˈy"), ("oignons", "ɔɲˈɔ̃"), ("août", "ˈut"), ("aujourd'hui", "oʒuʁdɥˈi"), ("YouTube", "jutˈub"), ("Wi-Fi", "wifˈi"), ("USB", "yɛsbˈe"), ("ONU", "onˈy"), ("PCs", "pesˈe"),
        ] {
            assert_eq!(said(written), wanted, "{written}");
        }
    }

    #[test]
    fn links_words() {
        for (written, wanted) in [
            ("les amis", "lez amˈi"), ("vous avez", "vuz avˈe"), ("on a", "ɔ̃n ˈa"), ("c'est un petit ami", "sɛt œ̃ pətˈit amˈi"), ("il et elle", "il e ˈɛl"), ("les héros", "le eʁˈo"), ("les haricots", "le aʁikˈo"),
            ("un bon ami", "ɛ̃ bˈɔn amˈi"), ("premier étage", "pʁəmjˈɛʁ etˈaʒ"), ("peut-on", "pøtˈɔ̃"), ("a-t-il", "atˈil"), ("allez-y", "alezˈi"), ("est-ce qu'il", "ˈɛs kˈil"), ("l\u{2019}eau d'ici", "lˈo disˈi"),
            ("dix jours", "dˈi ʒˈuʁ"), ("dix ans", "dˈiz ˈɑ̃"), ("dix", "dˈis"), ("neuf heures", "nˈœv ˈœʁ"), ("vingt-deux", "vɛ̃tdˈø"), ("quatre-vingt-deux", "katʁəvɛ̃dˈø"), ("tous les jours", "tˈu le ʒˈuʁ"),
            ("ils sont tous là", "il sɔ̃ tˈus lˈa"), ("en plus.", "ɑ̃ plˈys."), ("plus tard", "plˈy tˈaʁ"), ("deux plus deux", "dˈø plˈys dˈø"), ("un et onze", "ɛ̃ e ˈɔ̃z"), ("l'IA", "lˈiˈa"), ("huit font", "ɥˈit fˈɔ̃"), ("mon ami, le son est bon", "mɔ̃n amˈi, lə sɔ̃ ɛ bˈɔ̃"),
        ] {
            assert_eq!(said(written), wanted, "{written}");
        }
    }

    #[test]
    fn says_what_is_meant() {
        for (written, wanted) in [
            ("Il est 16h30, 4:30 PM ou 9 h.", "Il est seize heures trente, seize heures trente ou neuf heures."),
            ("Le 27/12/2026, le 1 janvier et le 1er mars", "Le vingt-sept décembre deux mille vingt-six, le premier janvier et le premier mars."),
            ("21 heures, 1 minute, 71, 80, 81, 91, 200, 201", "vingt et une heures, une minute, soixante et onze, quatre-vingts, quatre-vingt-un, quatre-vingt-onze, deux cents, deux cent un."),
            ("1 234 567 habitants, 2 000 000 000", "un million deux cent trente-quatre mille cinq cent soixante-sept habitants, deux milliards."),
            ("Il fait -5 °C, 20°C ou 2,5 %.", "Il fait moins cinq degrés, vingt degrés ou deux virgule cinq pour cent."),
            ("12,50 €, $4, £1, ₹500, 3 millions d'euros, 100 000 €", "douze euros cinquante, quatre dollars, une livre, cinq cents roupies, trois millions d'euros, cent mille euros."),
            ("90 km/h, 5 km, 1 kg, 16 Go et 30 min", "quatre-vingt-dix kilomètres heure, cinq kilomètres, un kilo, seize gigaoctets et trente minutes."),
            ("Sur youtube.com ou https://www.exemple.fr/a?b=1, dans C:\\moi\\rapport.pdf", "Sur youtube point com ou exemple point FR, dans rapport point PDF."),
            ("Écrivez à jean.dupont@gmail.com !", "Écrivez à jean point dupont arobase gmail point com!"),
            ("M. Dupont et Mme Martin, etc.", "monsieur Dupont et madame Martin, et cetera."),
            ("La 3e fois, le XXIe siècle, Louis XIV. Les deux.", "La troisième fois, le vingt et unième siècle, Louis quatorze. Les deux."),
            ("3 + 4 = 7, 10 - 6 = 4, 15 x 12, 1920x1080, 3/4", "trois plus quatre égale sept, dix moins six égale quatre, quinze fois douze, mille neuf cent vingt par mille quatre-vingts, trois quarts."),
            ("3-5 minutes, de 9h-17h, Windows 11, version 10.2, MP3", "trois à cinq minutes, de neuf heures à dix-sept heures, Windows onze, version dix point deux, MP trois."),
            ("Ça va ? Oui (très bien)\u{2026} « Super » !", "Ça va? Oui, très bien\u{2026} Super!"), ("**Deux choses :**\n- du lait\n- du pain", "Deux choses: du lait. du pain."), ("", ""), ("...", ""), ("\u{1F600}", ""),
        ] {
            assert_eq!(spoken(written), wanted, "{written}");
        }
    }

    #[test]
    fn says_money_and_telephone_numbers() {
        for (written, wanted) in [
            ("Prix : $1,234.56", "Prix: mille deux cent trente-quatre dollars cinquante-six."),
            ("Prix : $12,345", "Prix: douze mille trois cent quarante-cinq dollars."),
            ("Prix : $1,299.00", "Prix: mille deux cent quatre-vingt-dix-neuf dollars."),
            ("Il gagne $5M, 5M$, $2.5B", "Il gagne cinq millions de dollars, cinq millions de dollars, deux virgule cinq milliards de dollars."),
            ("5 M$, 3 Md$, 200k$, $1K, 1 k€, $5M/an, 2 M€", "cinq millions de dollars, trois milliards de dollars, deux cent mille dollars, mille dollars, mille euros, cinq millions de dollars par an, deux millions d'euros."),
            ("Prix : ₹1,00,000 et ₹45,000.00", "Prix: cent mille roupies et quarante-cinq mille roupies."),
            ("1,234.56 $, €1,234.56, $1,234,567", "mille deux cent trente-quatre dollars cinquante-six, mille deux cent trente-quatre euros cinquante-six, un million deux cent trente-quatre mille cinq cent soixante-sept dollars."),
            // A comma is still the mark of a decimal number.
            ("1 234,56 €, 1,234 kg, $1,5 million, 2,50 €", "mille deux cent trente-quatre euros cinquante-six, un virgule deux cent trente-quatre kilo, un virgule cinq million de dollars, deux euros cinquante."),
            ("Solde : -$500.50, €-20", "Solde: moins cinq cents dollars cinquante, moins vingt euros."),
            ("–5 °C", "moins cinq degrés."), ("-$1,234.56 (-£2, -20 €)", "moins mille deux cent trente-quatre dollars cinquante-six, moins deux livres, moins vingt euros."),
            ("- 5 pommes", "cinq pommes."),
            ("$20-$30, 20€-30€, $1,000-$2,000", "vingt à trente dollars, vingt à trente euros, mille à deux mille dollars."),
            ("$4.50-$6, $20–€30, $5-10M, 20€-30€/nuit, $1-2 millions", "quatre dollars cinquante à six dollars, vingt dollars à trente euros, cinq à dix millions de dollars, vingt à trente euros par nuit, un à deux millions de dollars."),
            ("5€/kg, 20-30 €, 3-5", "cinq euros par kg, vingt à trente euros, trois à cinq."),
            ("Appelez le 0612345678 ou +33612345678", "Appelez le zéro six, douze, trente-quatre, cinquante-six, soixante-dix-huit ou plus trente-trois, six, douze, trente-quatre, cinquante-six, soixante-dix-huit."),
            ("+4915123456789", "plus quatre neuf un cinq un deux trois quatre cinq six sept huit neuf."),
            ("06 12 34 56 78, 1400000000 habitants, +5", "zéro six douze trente-quatre cinquante-six soixante-dix-huit, un milliard quatre cents millions habitants, plus cinq."),
        ] {
            assert_eq!(spoken(written), wanted, "{written}");
        }
    }

    #[test]
    fn numbers_and_ranks() {
        for (n, wanted) in [(0, "zéro"), (21, "vingt et un"), (77, "soixante-dix-sept"), (99, "quatre-vingt-dix-neuf"), (1000, "mille"), (80_000, "quatre-vingt mille"), (1_000_001, "un million un"), (300_000_000, "trois cents millions")] {
            assert_eq!(number(n), wanted);
        }
        assert!(!number(u64::MAX).is_empty());
        for (n, wanted) in [(1, "premier"), (5, "cinquième"), (9, "neuvième"), (21, "vingt et unième"), (80, "quatre-vingtième"), (1000, "millième"), (1_000_000, "un millionième")] {
            assert_eq!(ordinal(n), wanted);
        }
        for (n, wanted) in [("XIV", Some(14)), ("XXIX", Some(29)), ("IV", Some(4)), ("IIII", None), ("VX", None), ("", None)] {
            assert_eq!(roman(n), wanted);
        }
    }

    /// Whatever comes: no panic, only letters that Kokoro knows, and the text can
    /// be put together again from its pieces.
    #[test]
    fn takes_every_text() {
        const SIGNS: &str = "aeioubcdéèêœçàùïntsrlmqghxyzwABEILMSTUXV0123456789 0123456789  ..,,!?:;'\u{2019}--/\\@#%&+=*()[]{}<>|~_\"\u{AB}\u{BB}\u{20AC}$\u{A3}\u{20B9}\u{B0}\u{2013}\u{2014}\u{2026}\u{2212}\u{D7}\u{A0}\n\t\u{301}\u{327}\u{1F600}\u{1F468}\u{200D}\u{65E5}\u{928}\u{94D}\u{A2A}\u{627}\u{DF}\u{130}\u{FB01}";
        const WORDS: &[&str] = &["h", "km", "€", "°C", "PM", "ent", "ill", "qu'", "l'", "est-ce", "12:30", "3,5", "1 000", "www.", ".com", "://", "XIV", "e", "M.", "etc.", "les", "à", "vingt-", "%", "27/12", "99999999999999999999999", "0,", "1.1.1"];
        let (signs, known) = (SIGNS.chars().collect::<Vec<_>>(), known_letters());
        let mut seed = 7_u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..1000 {
            let mut text = String::new();
            for _ in 0..next(30) {
                match next(5) {
                    0 => text += WORDS[next(WORDS.len())],
                    _ => text.push(signs[next(signs.len())]),
                }
            }
            for text in [text.split_whitespace().collect::<Vec<_>>().join(" "), spoken(&text)] {
                let all = sounds(&text);
                assert_eq!(all.iter().map(|s| s.text.clone() + if s.whitespace { " " } else { "" }).collect::<String>(), text);
                let odd = all.iter().find(|s| !s.phonemes.chars().all(|c| known.contains(&c)));
                assert!(odd.is_none(), "{text}: {odd:?}");
            }
        }
    }
}
