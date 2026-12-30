//! Published D&D SRD fingerprints and campaign migration lineage.

use storyforge_content::LoadedCampaign;

const SRD_2014: [(&str, &str); 43] = [
    (
        "0.1.0",
        "ad5cbaaeebe600ca7e697a74dd3dd420a8d46e3bfd1dd239c438731e9aecae6d",
    ),
    (
        "0.1.1",
        "c43317ee0bda9cbf5ee43fcd1fd681d75111687e39d272c7f2c450ab8e786571",
    ),
    (
        "0.1.2",
        "3e5ac32d1372db6b9f68f52c9bb24996765d0e3616d6d2022bc328f3a376d2ee",
    ),
    (
        "0.1.3",
        "992498e690cc2d55c0e4e6d47f796af8be134ad34d60a9e1eb14f8c4bb042bcb",
    ),
    (
        "0.1.4",
        "9bd71871bfd166aaeb7fff960c3ee72e4fbc3917f5ba8fb2f4b0090c9162f9d1",
    ),
    (
        "0.1.5",
        "a70b5a38f08c47fe816985a737a7d653c41cf90da3ebe3c34c1a8cd257fa831c",
    ),
    (
        "0.1.6",
        "40b2794eb4d71345d1d3b65eff361c912d6046783f841ccae968d9a300dfd35d",
    ),
    (
        "0.1.7",
        "9219f0759c9e455bb567aa3b80902e50233187e4427108c560c4a029582327d7",
    ),
    (
        "0.1.8",
        "c4eea8ead7774b81feaf983a80b8307513eea39a3676ac9cb40983a91d50f2f7",
    ),
    (
        "0.1.9",
        "3910e65c3d36a140d5cbc04eb4537345c646808e419593bd0f99144963c158e0",
    ),
    (
        "0.1.10",
        "1a7e03dfab1fe39b2afb048947c57f6b0b7a07ce9be18e5e4c2a07ac05ce9f50",
    ),
    (
        "0.1.11",
        "4d896749fe4c77b1f4006a151cc3a5f7ad9676ff9f80e4fe99503c1bcf304acb",
    ),
    (
        "0.1.12",
        "f8d54f98735101d37d5236daf3ed12067f94f90e6bf54b0693e987fd139924a3",
    ),
    (
        "0.1.13",
        "8a1188527d528bf7175136f8d4f6dda377ddd8020c4bce0cd107e5ca85576776",
    ),
    (
        "0.1.14",
        "33eb447c3fdef5f6ec92f9df27e4a1cfc9e0d733d07bd2a8e2f71c5a309eecc7",
    ),
    (
        "0.1.15",
        "bd45900621dd23937cf6d1442feec6f5217d17d795510b69dc374e9bbbba2b5a",
    ),
    (
        "0.1.16",
        "7bf6174639b729a6646154797b5ef9417f676624b7717c89b8b29a539aaa0ff0",
    ),
    (
        "0.1.17",
        "0acdf3d07ce7bf8e4c80f38e89bb7012292e88312842dd384f7f7866e68d7614",
    ),
    (
        "0.1.18",
        "f7b61f5c262e50086fd7d463fbbcfd2be30323440f784b1467e0bf4496602f4a",
    ),
    (
        "0.1.19",
        "24f7feebfa0c0ea5b247b280f1d8c49731bc80f2194b68f9d5e477ae5e2bc00f",
    ),
    (
        "0.1.20",
        "fb10841ab405a95549846f1238aa5de73b184c40dd1d62d8525a8d7018d0b378",
    ),
    (
        "0.1.21",
        "ec416f05bb01720bfcc1a8dd4379eacc71302fc95c3959e9232454de819924d5",
    ),
    (
        "0.1.22",
        "438efccc1e3d4387826a45b16c93544e03971f4bccc82cfe286c003103a3fd77",
    ),
    (
        "0.1.23",
        "e0ad7587f1c0c16586b68537c598fe5fe884634dca10fc94ad5e2d0cc96fc8ba",
    ),
    (
        "0.1.24",
        "7b7c65947100c06bfa286cc25785e6498bf183d6feee99c8b06f2fb9eb8b4b0d",
    ),
    (
        "0.1.25",
        "a3d74f04ea30861f9e38eee909373418274be464830ee6d944bb8f8210d6aa91",
    ),
    (
        "0.1.26",
        "76f87c16b2eb603c248d0a62ae026244baecde65d2d1f558a76330db78432f89",
    ),
    (
        "0.1.27",
        "9ce56801bb29ee616bc3a328cc7774fef9c980946aee98adda3d0da82e84932e",
    ),
    (
        "0.1.28",
        "23430a2c2d213308d9a6513efe3fbab9278d1d438727a99bd66aa7b2dfc86025",
    ),
    (
        "0.1.29",
        "08435969f755bb2269d28b3f1e74efc55ddacd7a9ed6fe8dc2b129d81a058938",
    ),
    (
        "0.1.30",
        "f12b2ebdd962cf34b2651e32ee3a3928ecc6ea41cae25743e41afe84b73f7f85",
    ),
    (
        "0.1.31",
        "9a7981fbc750646780045f1e56e5d00c25539463ebac50d572549c60032d1672",
    ),
    (
        "0.1.32",
        "d922b60f92e565a084321cf206d79abe49e0e3f711c3e5033b7a4e9a587b3aee",
    ),
    (
        "0.1.33",
        "6fb17d39c70087c7496c22d0f62ef705fcfd811e0c4a83c70ff2f5b196875947",
    ),
    (
        "0.1.34",
        "458f882e76f20af64c0d2569acc8d78f160ed36c455a3c9e610d10b8dd32db02",
    ),
    (
        "0.1.35",
        "9c54a345bf2131614e07c4895adbe567e21394b47d9402290363e437329519bd",
    ),
    (
        "0.1.36",
        "e17f11b73d92e73a06ed201389ffd400840fd8bb842faf681cc8384457a00565",
    ),
    (
        "0.1.37",
        "86c6ec6ee6f5ff5e36db66b77823fcf8c03a05f6aa7fe892b844032e0a768004",
    ),
    (
        "0.1.38",
        "d2e8ad84c885d9abfb86ed69cf94ba2b738e37f2d66a350e54c63be142d379d3",
    ),
    (
        "0.1.39",
        "b75edce7012467cf01d331025cde60609fa349f426acaa02a1e5f6fb2b3e51fd",
    ),
    (
        "0.1.40",
        "71308918044198961ae21eaf5f7078270fa7fc6c67c55423a780b120b23472d5",
    ),
    (
        "0.1.40",
        "40b3f7accf81bba3a392161b5304cca113659cfeab05bd69bfe9eaf235142526",
    ),
    (
        "0.1.41",
        "87cb8b95f031e4b4ca955e33046d03e3de16edae600b7d8720bd9dcf80a3574d",
    ),
];
pub(crate) const SRD_2024: [(&str, &str); 58] = [
    (
        "0.1.0",
        "c575bb555d83130f9d0e7ea64eca6e0f5c48ba5c60046080771b6c9ce553a63d",
    ),
    (
        "0.1.1",
        "0bab935828f2226c91b4efc9e23daabe4a0d16a92f165610e1dd456ef98242de",
    ),
    (
        "0.1.2",
        "6913a35bd8980468110ab5b0fa20da8e70e849c7c6c30e625e1b78578bfb0981",
    ),
    (
        "0.1.3",
        "2daba6e9e022bda99a19dfe15eef61820067dc89c1b6b5d9fd2537e1d40c22a0",
    ),
    (
        "0.1.4",
        "1bba93f42b0e602910c05f4b2aa0313e7991afb6733848063d79afb3add82f74",
    ),
    (
        "0.1.5",
        "cd35543d9f0c48a94f7d6e60cd61236706169ea1c32d85e44856461b0b7fb85d",
    ),
    (
        "0.1.6",
        "cde05e0bc7ae1ca9e5875c0d45e77c177a9d4dfa7f74e338e3663d03300b0f6e",
    ),
    (
        "0.1.7",
        "d593a85d2afe8798084e3686c0e9cdcc9dc02914629b064525f1a33f0bea62fa",
    ),
    (
        "0.1.8",
        "57fe2b8cfd7f1d20c266ac080537dbdd699d3f160d6f8002c1e3930afe656100",
    ),
    (
        "0.1.9",
        "d21ffd77729f52a6f8b86d80d73144e36e34d5ea1092ceb91a6f4586117c329f",
    ),
    (
        "0.1.10",
        "ed17c8ccc2a8587ce1791584dd5f739be0c72f715ac0061b1f772c4efd894469",
    ),
    (
        "0.1.11",
        "5fbc91d37e147d8274dc16ca81fc5e9889cb4c9f45f19f784eb9899a608ee7ac",
    ),
    (
        "0.1.12",
        "1fe3c322eaba7b2369779548710c4d591afa4db92804173fdd7eb9de2b3b276d",
    ),
    (
        "0.1.13",
        "a4fd20548534e2a85aab5ac2326815e23595543606f22d13f0adae69c8c4cc8c",
    ),
    (
        "0.1.14",
        "2fd3a501b6109347c3d170652175acb5e2ce7d273085b888a7337c22cddc7986",
    ),
    (
        "0.1.15",
        "79b31930eefeb3dafb062b8d3aff70860d3940f8c6060af14a4b02ddb5995f05",
    ),
    (
        "0.1.16",
        "d6ee310e1aceed82f4a1df260e0dc9d9af859330849714885852f68c987ada09",
    ),
    (
        "0.1.17",
        "000a674862213b897b4c971edc11379813c4e6d0c07290f4c74f1ce5d1312415",
    ),
    (
        "0.1.18",
        "312879f001dbfad050896f92b67983873cb845fa0845dfb5ac877965d949e396",
    ),
    (
        "0.1.19",
        "f32631ad20dbb1c370861009e17a0f88dbcb8e303c0e656c7a8af51615fbf04f",
    ),
    (
        "0.1.20",
        "f26444e9393f58c892fd1cfc338cf6f2bf7d04972bda064f8905616a5bdc6290",
    ),
    (
        "0.1.21",
        "5e94e7b6cd55bc6ea926150e79df179a9ad0431556b797557538c294118e483a",
    ),
    (
        "0.1.22",
        "135ecee5771c000924d389d5852f8ae60d5a691b02123247eac42e8485350c97",
    ),
    (
        "0.1.23",
        "1f46c04bee488fe8f61d3a98928923e70980b06cc251c48aad8f29ee4932fca8",
    ),
    (
        "0.1.24",
        "855676d729bd077c5b1c9021c5e410fe0a08368a1d0edc7bff40d58ce45eaa9e",
    ),
    (
        "0.1.25",
        "b0e3b82474f4e87111940c7f64f56926d6fc9113612d1c83c77a0a2d9c82656f",
    ),
    (
        "0.1.26",
        "967e8189bf059972cf2ee361d80bf8b0468e701954cfa0ee9aa366f46afbab09",
    ),
    (
        "0.1.27",
        "4677a220281e29a3dc5f8d5f544b778af4ea421dc73bcb018f7edc92dce70802",
    ),
    (
        "0.1.28",
        "7443fc0ce079477fc865750c1762f204f66c983eb2e3b1228c44e16de30d13c4",
    ),
    (
        "0.1.29",
        "1399dc1b8d59c9edd089c3f5ef3e04449b8bee24654864188d3b9b1aa00b1300",
    ),
    (
        "0.1.30",
        "9d28dcab9a3bd133f909fa763b44f8f693f922c3be46069fa4e888b60277176a",
    ),
    (
        "0.1.31",
        "08776a784613d50d64cd2e3ae1076a7757c9f50e959590f8d866f9657043381f",
    ),
    (
        "0.1.32",
        "e1737c85e346c3255cec9c975bd47a517dd007d4072bfb8fe83f464db3cf75e0",
    ),
    (
        "0.1.33",
        "356cd7cb15f75eaf56373993d45eef6b9a1d2a6f1d314487e5df7155274c43ad",
    ),
    (
        "0.1.34",
        "2e522f007476a47d1b6584b5393e4720b5dd2529f06484176e10e1bce531aa32",
    ),
    (
        "0.1.35",
        "92e5014e13d51320133688ac0002aecd91976f74b629f29300a4bc035ebf63e7",
    ),
    (
        "0.1.36",
        "8edb6c710eb8a5a6e52fe4365767d6008331b034d4f422c6e5cd62c34243f6f7",
    ),
    (
        "0.1.37",
        "c842813c782798d62dd84e82dc06a1dcc8fb1888289e2ad23471ccf379a38278",
    ),
    (
        "0.1.38",
        "26f7348e1d0f122fadd67db45413c04ef26cfe80a153d9c5f181ef1a89b985c3",
    ),
    (
        "0.1.39",
        "8100f74dd85d9974fe5390c8f427a70522b0f6a239e1deffa6d67ce566c5ac4d",
    ),
    (
        "0.1.40",
        "a3947b9f98b9e45735af98ee0c856e9c1d00f0b341ccf624a7f305151cb5722b",
    ),
    (
        "0.1.41",
        "5e79a5d26304bf26aa9ee7628b7f442d34a9d96d5556799b83c0cf97d8292301",
    ),
    (
        "0.1.42",
        "013d8536a716c914b0b94a47deb6f1272c3a5913b7394df2424fef9abd517ea3",
    ),
    (
        "0.1.43",
        "094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4",
    ),
    (
        "0.1.43",
        "432fff17fa472994e6d5c6e39a364b99a6de686339ec751f57628b749d4d32ab",
    ),
    (
        "0.1.44",
        "ed805c99fee09e8a83aac15fc63c5e37268753da72161c2100e33b8bef73cf7c",
    ),
    (
        "0.1.45",
        "c7079d39208a14ceb7fb86f90e18caa78e4245e8dc628b7c420fc6ceba1fe2a8",
    ),
    (
        "0.1.46",
        "77834d51c4584668c139b6a8de3d5223c9f56bf84b56dcad12006f548c91621f",
    ),
    (
        "0.1.47",
        "2a46f4088eb4c33f4e20c33c790300fed558f0696e6e0558f1666d095d260278",
    ),
    (
        "0.1.48",
        "f8715c05eb38105b8fc9b92e295ee2e8639f23024480238199715ea564fba7f3",
    ),
    (
        "0.1.49",
        "922b0bf89555ebe305359c71afa91b4c96e230a50b38504e21bd7c3eb3c812e3",
    ),
    (
        "0.1.50",
        "1c763acba356b1dee9efd8d3cabd32f8aab500da52c001dfe754d2c69db69ea6",
    ),
    (
        "0.1.51",
        "54197c555b3e70488844450a7d8e6e0955f609f8032507c5446329f45e3aa421",
    ),
    (
        "0.1.52",
        "a60625e5f28018e0f728fcaf166cd12d8e15f71deb117f7a093fa647a99f659b",
    ),
    (
        "0.1.53",
        "204a909d8c6fd5b4bc92a5488f208c9cc89ef17e8a751b4c6f647ff4281f9792",
    ),
    (
        "0.1.54",
        "7f23f47118730ef90a7d9b9af6201af50aeba66243ef07c12fe648759ed7046b",
    ),
    (
        "0.1.55",
        "5276293a6ba90c7afd59c891b920b7e4d43a3736bfabf8a6d3fa0c9dca7c79e9",
    ),
    (
        "0.1.56",
        "6406566289ae6eefe2df5972c0430922086d028376817ce02131736d884e1f59",
    ),
];

// Standalone .1.57 was published after the embedded Wizard .1.53 release.
// Retain it as an exact standalone predecessor without inventing a campaign
// release that paired with that standalone-only catalog.
const SRD_2024_STANDALONE_PREVIOUS_RULESETS: [(&str, &str); 69] = {
    let mut history = [("", ""); 69];
    let mut index = 0;
    while index < SRD_2024.len() {
        history[index] = SRD_2024[index];
        index += 1;
    }
    history[58] = (
        "0.1.57",
        "412dfdaf68a7f1373b749a440e11354ccb7feaa8a00b926508b4059815c78438",
    );
    history[59] = (
        "0.1.58",
        "53679eda1f8da3b794a91cb283bd5500816fdc78e7f31d2f8d1a8c2597e5093f",
    );
    history[60] = (
        "0.1.59",
        "b04d65264bc5114c2aa39b833038721de4c09abad69a1975f42967129eb480d5",
    );
    history[61] = (
        "0.1.60",
        "e12e24aa8f197470e1c8c70aaa4d17c34137ddc31e503f5e8b6c093111328f34",
    );
    history[62] = (
        "0.1.61",
        "5ee00e24fc37e82c4f05e762db04b01016e87b64ca99e7313263b44b03dfc053",
    );
    history[63] = (
        "0.1.62",
        "b8ba0ceeb9df805209ca01e34b13ea76fb49bef76433266b2c04a096e540ca42",
    );
    history[64] = (
        "0.1.63",
        "63780960f7835132d4b9a961766ea020d37a4ca9306c19875a87e8c46a990a86",
    );
    history[65] = (
        "0.1.64",
        "b1a4fdfe19f9c005370b3f978e27f49812e2937e02d7e164794ba0c82fd65ab1",
    );
    history[66] = (
        "0.1.65",
        "3e518060fe725bf5bb3e7ef5d8eae2ed9d90dede92422f4e04c37987036ef525",
    );
    history[67] = (
        "0.1.66",
        "f3e72b262dcdfa444611f601e7b5efde1443c1c112c31d4bdab5772d876bcafe",
    );
    history[68] = (
        "0.1.67",
        "f161e7208b851a749ed25189403b0253fa24a79014ce93d196f097c9b03e206d",
    );
    history
};

pub(crate) const SRD_2024_WIZARD_CAMPAIGN: &str =
    "990ffece0a1c296343caecbe59354020288dbf70de0afd57a390db76724bbd46";
const SRD_2024_WIZARD_PREVIOUS_033_CAMPAIGN: &str =
    "672cc3a966128b8cfe1485768749f718228c8e968f2a8f0eaaff7bf8059795b7";
const SRD_2024_WIZARD_PREVIOUS_033_RULESET: &str =
    "0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb";
const SRD_2024_WIZARD_PREVIOUS_032_CAMPAIGN: &str =
    "a0fae0af98dfbe5145595c743ca1939f58e16b1c8eec67f6331b6ee7203d8ab5";
const SRD_2024_WIZARD_PREVIOUS_032_RULESET: &str =
    "f0306f34d6592ab0df9e3359dfc2ec8f189dd1abf77611de1d731b944723a084";
const SRD_2024_WIZARD_PREVIOUS_031_CAMPAIGN: &str =
    "0a75f0352cbfbed69979c86f187492ad7c9b9584de34044688c325d2cf80fc3b";
const SRD_2024_WIZARD_PREVIOUS_031_RULESET: &str =
    "ee2e6bd62eb838f4d7f672a3949cf76e2fe2667eb0f071ec55bf452cf1eef0e5";
const SRD_2024_WIZARD_PREVIOUS_030_CAMPAIGN: &str =
    "33d5a90b703b34540b2a9fd96317b96f0b0142669c46d075bee2404e361e1b60";
const SRD_2024_WIZARD_PREVIOUS_030_RULESET: &str =
    "3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_029_CAMPAIGN: &str =
    "a5b7c71f25231a25e79df9fbdd6651f9e0dce34d91d3a26016226bd75b1222ca";
const SRD_2024_WIZARD_PREVIOUS_029_RULESET: &str =
    "621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_028_CAMPAIGN: &str =
    "a2ca6a57d39944a774104a59add2bd144ab1613d08c0ab1d2cc4c6db5cf0412c";
const SRD_2024_WIZARD_PREVIOUS_028_RULESET: &str =
    "fb8591188c6037582272a79e0e057e9be5431fbce5aba15b2b136e1135fd2a83";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_027_CAMPAIGN: &str =
    "97b9bd41466ca5180898a64dd726925ae38cab61ef345931c1552daf0da04964";
const SRD_2024_WIZARD_PREVIOUS_027_RULESET: &str =
    "6d7df35d6c06b88fe8b17fdca9eb9efac6bd5ea95a92786cf4abbb41b9772bc8";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_026_CAMPAIGN: &str =
    "f7189af3d051b6497f442dcd8b75e69a435288fddf90a435e88a24fe7706e496";
const SRD_2024_WIZARD_PREVIOUS_026_RULESET: &str =
    "d637a5db7071b7801d806246aa592b23bd8de2ffe6a51d48bf82f257412f40e4";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_025_CAMPAIGN: &str =
    "d5b5a3f21928c32b83a13cad1942ba0bb80702c25e4b68089afb881ecfbbf99a";
const SRD_2024_WIZARD_PREVIOUS_025_RULESET: &str =
    "0987f467324ee671435e9649a1b791575ab5b659b50a170191742657460e04fd";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_024_CAMPAIGN: &str =
    "ff33a7e44da218e2d94c61c9f6af2293cfddd14dcd73205ced8cf3fdb86ddf39";
const SRD_2024_WIZARD_PREVIOUS_024_RULESET: &str =
    "a1b873ae61ed1a267cbd886333110919689a22c1f3b6e7c862e29eb6098eedcd";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_023_CAMPAIGN: &str =
    "6b38f91185ab76ccac9840efb6615647f30fe236da4962712b8d2c111492a9cb";
const SRD_2024_WIZARD_PREVIOUS_023_RULESET: &str =
    "f41366ea36c0d16bf148a58a68c41197fe5011ea9ac392e29e2fef241b332e61";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_022_CAMPAIGN: &str =
    "b2a5a7fc24854945315209217c89f66b5169479b55d8987d9d33bd0a894084ef";
const SRD_2024_WIZARD_PREVIOUS_022_RULESET: &str =
    "62b516531da79f643d0d7de877def5200209415adee098e0acb3ba0bb81af800";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_021_CAMPAIGN: &str =
    "6fe5daca8f1d1d6ea45f6f1bde7dd91462cdea59a8a685a7cda59c6c91f25cab";
const SRD_2024_WIZARD_PREVIOUS_021_RULESET: &str =
    "d25e2b34c12906b3ae490445be6081e79cebcb9ca3372fd625a02eb73824745f";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_020_CAMPAIGN: &str =
    "2b12aa19d5c490e9a0917afa27af5b77be61082a689b37e8562285182de9521f";
const SRD_2024_WIZARD_PREVIOUS_020_RULESET: &str =
    "381eb1952179efe1346cdbc5a89e3ec956419e7b176cecc32704c7abac1eef75";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_019_CAMPAIGN: &str =
    "298578567ed9b3f4bf109eb86bb516e2f2e40ad3da2114ba120a58ef81144a54";
const SRD_2024_WIZARD_PREVIOUS_019_RULESET: &str =
    "92b00127adc226fd891d8938d0bea6ddbf850ae6d0d92caf441cd0cedb6036fc";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_018_CAMPAIGN: &str =
    "6cee940b97965baaad9be0a8f6ea14662009d07d6ef7ba5d33189b89b29ecf87";
const SRD_2024_WIZARD_PREVIOUS_018_RULESET: &str =
    "593ead04492cb1f1497b8bca117f531daa5da7a4cdce91a1c0e4cb34e0fd3ab9";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_017_CAMPAIGN: &str =
    "a9bfa5b91bd41b9887e6ab5625315179ea40b69532692863d238f946e1b9968e";
const SRD_2024_WIZARD_PREVIOUS_017_RULESET: &str =
    "60c8b1a55e819390f8ea552da23015d9d9f383581db78ee19d11684064c0228f";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_016_CAMPAIGN: &str =
    "a3110eae5306088c5e50ec5105c34278271ac0582a44b8d65b3d84692dfb24c6";
const SRD_2024_WIZARD_PREVIOUS_016_RULESET: &str =
    "23f4f6305d81974415f2ef34524dc9f2512113aec7da74df5aeb4d0e00fc2ced";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_015_CAMPAIGN: &str =
    "43b81d36e85d8fdd1db4126237fda2ac1629b4058d4727379ab160657a0d29f8";
const SRD_2024_WIZARD_PREVIOUS_015_RULESET: &str =
    "92bf05826f8f898a7b0705b398068d7dd405fd47e4db778fe8d0981aaa793205";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_014_CAMPAIGN: &str =
    "cb73a30ad58a65250d3a784c923f2525e5b8f0bdea1e533a1b74fd64f04e4d0d";
pub(crate) const SRD_2024_WIZARD_PREVIOUS_CAMPAIGN: &str =
    "56493c3e4009ac860cf8e68e87a45d93548169567fd1af7b815604375fedcc55";
const SRD_2024_WIZARD_PREVIOUS_013_CAMPAIGN: &str =
    "27d5fafb8bcddb974bc69cd4a2a79f0e804d012c7f006fdc55628d5263112770";
const SRD_2024_WIZARD_RECENT_PREVIOUS_CAMPAIGNS: [(&str, &str); 20] = [
    (
        SRD_2024_WIZARD_PREVIOUS_033_RULESET,
        SRD_2024_WIZARD_PREVIOUS_033_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_032_RULESET,
        SRD_2024_WIZARD_PREVIOUS_032_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_031_RULESET,
        SRD_2024_WIZARD_PREVIOUS_031_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_030_RULESET,
        SRD_2024_WIZARD_PREVIOUS_030_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_029_RULESET,
        SRD_2024_WIZARD_PREVIOUS_029_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_028_RULESET,
        SRD_2024_WIZARD_PREVIOUS_028_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_027_RULESET,
        SRD_2024_WIZARD_PREVIOUS_027_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_026_RULESET,
        SRD_2024_WIZARD_PREVIOUS_026_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_025_RULESET,
        SRD_2024_WIZARD_PREVIOUS_025_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_024_RULESET,
        SRD_2024_WIZARD_PREVIOUS_024_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_023_RULESET,
        SRD_2024_WIZARD_PREVIOUS_023_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_022_RULESET,
        SRD_2024_WIZARD_PREVIOUS_022_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_021_RULESET,
        SRD_2024_WIZARD_PREVIOUS_021_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_020_RULESET,
        SRD_2024_WIZARD_PREVIOUS_020_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_019_RULESET,
        SRD_2024_WIZARD_PREVIOUS_019_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_018_RULESET,
        SRD_2024_WIZARD_PREVIOUS_018_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_017_RULESET,
        SRD_2024_WIZARD_PREVIOUS_017_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_016_RULESET,
        SRD_2024_WIZARD_PREVIOUS_016_CAMPAIGN,
    ),
    (
        SRD_2024_WIZARD_PREVIOUS_015_RULESET,
        SRD_2024_WIZARD_PREVIOUS_015_CAMPAIGN,
    ),
    (
        "f6299f91878ec8950f756cb1475bd43efe8f3a95db112eaeeddd159297d353bb",
        SRD_2024_WIZARD_PREVIOUS_014_CAMPAIGN,
    ),
];
pub(crate) const SRD_2014_WIZARD_PREVIOUS_RULESET: &str =
    "40b3f7accf81bba3a392161b5304cca113659cfeab05bd69bfe9eaf235142526";
const SRD_2014_WIZARD_PREVIOUS_STANDALONE_RULESET: &str =
    "71308918044198961ae21eaf5f7078270fa7fc6c67c55423a780b120b23472d5";
const SRD_2014_WIZARD_OLDER_RULESET: &str =
    "b75edce7012467cf01d331025cde60609fa349f426acaa02a1e5f6fb2b3e51fd";
pub(crate) const SRD_2014_WIZARD_CAMPAIGN: &str =
    "8d475e7f98f43f644128afe43bfdd83924c903638060b152859cf95d009491f6";
pub(crate) const SRD_2014_WIZARD_PREVIOUS_012_CAMPAIGN: &str =
    "48959e6be8899a99bc90a7859a0da715b9d5cbb6adfe5f17684c42dcda2af71e";
pub(crate) const SRD_2014_WIZARD_PREVIOUS_CAMPAIGN: &str =
    "dbea6a74ecc776797fd056f77ca356dff3d27cc993c0bb82312cc0a1d1168e61";
const SRD_2014_WIZARD_OLDER_CAMPAIGN: &str =
    "ef3cb8c1704f77662662494dc0348fa400e4d0dca560d69ff91509032e9ccc3f";
// Published campaign pairs stay fixed as the embedded content advances. A
// fingerprint derived from today's campaign would invent a historical save.
const SRD_2014_WIZARD_PREVIOUS_CAMPAIGNS: [(&str, &str); 28] = [
    (
        "0.1.6",
        "4541b967dbf2f7025aae924d5a8d8d570841f58346e292fa4ccb624b12f8c318",
    ),
    (
        "0.1.7",
        "4153913f95bbe47708dd2b540caca39fa392727afe7382125beee7997c5ceb9d",
    ),
    (
        "0.1.8",
        "3a8edecf70c17e2658b7ee877922bdf70804064af3d801869eb918455e8d8e7a",
    ),
    (
        "0.1.9",
        "b26dcaf5139e9f61206ba41e8848f227c7af193bf6fb95c988a522b4a4e42aa8",
    ),
    (
        "0.1.10",
        "394967a5934db455b3ee773a48e9de24c8625e400cf2845e06bb822d7a08c161",
    ),
    (
        "0.1.11",
        "abbb4b556da47dab28d10072a8d8649622afbb3137f5cee492418dc10d69c995",
    ),
    (
        "0.1.12",
        "9a6be92fdc31a4e0fe525b9099e27c17e010ac81355dbc92c2b24cfdc1530dc4",
    ),
    (
        "0.1.13",
        "a2335331894284d4c5f62c340a68fa6eea32a590f036655b51848b30fc151662",
    ),
    (
        "0.1.14",
        "10f2bb56910a499393b698178f079f086b3576cf88e04d5c6138e7dcb893cd0c",
    ),
    (
        "0.1.15",
        "92409bd587e2b65ba08453fce9142c480d5bb8b256d345eb51e1ee8236e7fa3d",
    ),
    (
        "0.1.16",
        "2c716be9b2b8ff25e72568f8c2aa6ef0e927d1a1a2e0509320f13593a6ae1034",
    ),
    (
        "0.1.17",
        "fae21756b76807213a40b61b76dc680cabcdc5f770c84ee0182a61bb13b7708d",
    ),
    (
        "0.1.18",
        "f9f30cb61e0b81163ccdbad6cd2c4b06e5590831826d6638bd7f42406666ea85",
    ),
    (
        "0.1.21",
        "f7af6c0968a63985fb1af6948fef9c33a0514d9c25933e0f790c8d698aeaefb5",
    ),
    (
        "0.1.23",
        "5cbfb206e7c881b26b7ab5b237e44213d5f34e332ecec8e7e4e8414c2b390558",
    ),
    (
        "0.1.24",
        "699b7955d04b77f3fffe10e552651903004fe455857e67838659ea00bedc98f7",
    ),
    (
        "0.1.25",
        "a541799b4fc935a833d460efe7b10bcbb833f44969ff2c8d010420501c9c1de2",
    ),
    (
        "0.1.26",
        "b3193c175380c0d7e902d226ce26a9301800ef91e436646a8248d515d93f9b19",
    ),
    (
        "0.1.27",
        "25eb9546a4ef7ddefaddca216d43dbfd1a83ada71f6ecac5c86774a8cb27f285",
    ),
    (
        "0.1.28",
        "0b91de85bd67671f094978120a8866a18f2babf7a37e6f644e0a6c3011587b54",
    ),
    (
        "0.1.29",
        "1231d3bb465342496f2003c14cbc5ed410f920e2a69caa961cf3261cb59e6a7e",
    ),
    (
        "0.1.30",
        "36507bfb7ac932b64ca886e92524cdee1571e197599da6707203d202f5a4c01c",
    ),
    (
        "0.1.31",
        "9bda0a663d2bbe0f94d0e5792c7b1b12a7316a4ed5077320cacb3c607c5b5b34",
    ),
    (
        "0.1.32",
        "98988acf79ab9e706e3ff5a6c6bb7bf6f48d96a607325adce5051d6939dc2295",
    ),
    (
        "0.1.33",
        "e1e6f977dd209c0ebed9a45c1c535b7a1a3f6bde8d8f92c6c14d1a80b7eff62d",
    ),
    (
        "0.1.34",
        "cee91b02a31a199795dcc690a72f71bdb787535693c69ca0709b65e19f196b3a",
    ),
    (
        "0.1.35",
        "9beb78e6ded1590eff1d64824f1d08ceb3121120c6a597c39760616475201acd",
    ),
    (
        "0.1.36",
        "341e129e996f7ac929518ffe25fec2cb07b7a3475690eb39f8a8b9e7826898d5",
    ),
];

// Each entry aligns with the same-index ruleset in `SRD_2024` and records the
// exact Wizard campaign fingerprint published with that ruleset release.
const SRD_2024_WIZARD_PREVIOUS_CAMPAIGNS: [&str; 45] = [
    "478bb535c1b6f33898f2bf19ff1f5353809b3774634cd0894e66ef9a675d4f80",
    "0c7dba7890b077e585c38bffd995874528f1d72e3d2cc277ab6f6d129d0ef4b1",
    "c3ad66cf885cf403745457b70dd0024fceb68320ab996109fd8f2e5df9d37b2c",
    "d5a8b99a410ba496c3ef451620abd015056d1b2e7c2aab792de253f9706e08d4",
    "717e952034a75627294766e2621a42ba740e6e3fbf27eb51166750d2fbc07ea9",
    "39021ef9b48dc1a886b1eeeff2761129989a3f2546bcbf3fabdcf2a1692879d8",
    "54d888f8f3bc3bcb8a907b55431593e65ab4056ded4cbc6448d0f749e7a519fa",
    "d864f7b5882dcf653f8675b10a748120ac1d33aae3973fa61d6fb04bdace20d8",
    "ece34411afd26763b1705fd26eecb9ac3ee4479a009a2b42b962f3eb22a2bd81",
    "6d42ed26ab55ce35dc76ad78f145cdd63015936dd30269a01c0d531e64a940ad",
    "e3e41b3ca8b8baafdb06438246148beed8da41693c25b475f5ee29256df8444b",
    "ddc7efd6bffc5e8f44252f7b55558c5b3d21150c584b10e8da6a5ec9e370fe2d",
    "d555810776ac619ad585b5e864952a38f3d8e2941f3598a8520215774ec80930",
    "99ae06379873fafb55d39079c425d7df612c7f896ac8b962fd0343dafb4d6017",
    "a751b9bc02fa639f4064e2bdae347db402c20782a37659eb18afead1ef50d9fc",
    "72c302b3122793ed29a4deb741b2728dfdb177332beb5120bc1fd73dd5619bbd",
    "6e38d97be5c1c3ec7511286d4c0cfee146d557fa1f7f95c136bdad4b12bd6e82",
    "84358b408d182f96e25b79bd80d11d16485bc574fd9a16bdc543c70da99f0b58",
    "e63103522387d0d91818fd4ae6d76eb03bd77641298e5471b7a2c24174646a3c",
    "9b9c4849dc757d2ab454b8946187bed34e5fdbb4f034405216753a236eabda77",
    "91a30d600f1992129686372413dad29da57acd494b40306a91bf442a7dc9e4ed",
    "bfd6957fbd31b942554d33a60cd0d45597e2d75258d243763d2e33872edf3b99",
    "d60f755dd5ef894be6fd8e6fca63f2748c21f83545edd2ed4dd1e0ece8276baa",
    "52cbbcf1d7e78867dd4bfb8824442757344dce0a93a0932dfd705cc7fa8fef0e",
    "857c7081f9c5eb8fecb3d33d046af960cdd6d96f03109cfad4e670f031ffa2fd",
    "5a8af94f5bd6a2f7140408ae14ac9cebf26b2321f26822cb216057563b7f64cd",
    "7f491cfbf1638d360b7fe71bc7c414eda38ec637e803b0cb286a60c6fec38f9b",
    "699cc55b581c12016c65d82921815e755411c2d18df4f2f54481e98ab8ebddf2",
    "93cbf1de6cf7bb0532a1046a8e18ab4eb729acd81dc5e7f1d311f0c20d2546a3",
    "78ed2b0e450338c57a61d2b6bd05c8abb55afef54a45b3d51cc5c3e703e53ff0",
    "07f3cf4cf039b16f4ed0aa8e6a508fb20de966f2265fb5338f6a0a1d0ae4112d",
    "2e17db3f2934289493d5bda8e20c717365bac014771bd3380dc84e94c2b44199",
    "ef569c3bf59fc417c5d18916adcfec59dcd55755de3e7b15a8b4ddfa4d367e86",
    "ede1a305843fba17c13a4c96c359a19edcd49816a44ba2f9d4de4bfacbe46936",
    "7296c01c8cc5657b3790410443831f079183ac3ecfbd907afad359350d98dd46",
    "50d967c6cb3f319a15602267a51a393dc04fc76dec7ebf792a5fb23669267f7e",
    "5cdda43c12188c4662ad929a17b4bdb954faed6f2849d5055868e3ca471a9dc7",
    "7f55545c352d48fe7ebdc2ebc07a63d0e8f3b0af56ac90d7251d8d9f8be7e945",
    "ac8d4ad1b9cd25d828fe1137a89ebab70b42589c7c6930227d8fcbb521ba8a51",
    "da5722cb804c0dfb66a9c0bc98add6c126bff9a8697e500b24192555c059b959",
    "b4c2f8df8fe2c8b24b68ec19d9b66b7fa3a8c2f920adf5f04ea6580b9418bb18",
    "c4d68cf68e27a65b97be281dfb1098390187166f662148240121c1563e1007f1",
    "b3fc04f5366f481d8d0c2abd5894c5383b4fbb78b8255b25e2151abf113a1cdd",
    SRD_2024_WIZARD_PREVIOUS_CAMPAIGN,
    SRD_2024_WIZARD_PREVIOUS_013_CAMPAIGN,
];

// Preserve the shared SRD history through .43 and append exact embedded
// releases .44 through .59. Later standalone-only versions were not embedded.
const SRD_2024_WIZARD_EMBEDDED_PREVIOUS_RULESETS: [(&str, &str); 65] = {
    let mut history = [("", ""); 65];
    let mut index = 0;
    while index < 45 {
        history[index] = SRD_2024[index];
        index += 1;
    }
    history[45] = (
        "0.1.44",
        "f6299f91878ec8950f756cb1475bd43efe8f3a95db112eaeeddd159297d353bb",
    );
    history[46] = ("0.1.45", SRD_2024_WIZARD_PREVIOUS_015_RULESET);
    history[47] = ("0.1.46", SRD_2024_WIZARD_PREVIOUS_016_RULESET);
    history[48] = ("0.1.47", SRD_2024_WIZARD_PREVIOUS_017_RULESET);
    history[49] = ("0.1.48", SRD_2024_WIZARD_PREVIOUS_018_RULESET);
    history[50] = ("0.1.49", SRD_2024_WIZARD_PREVIOUS_019_RULESET);
    history[51] = ("0.1.50", SRD_2024_WIZARD_PREVIOUS_020_RULESET);
    history[52] = ("0.1.51", SRD_2024_WIZARD_PREVIOUS_021_RULESET);
    history[53] = ("0.1.52", SRD_2024_WIZARD_PREVIOUS_022_RULESET);
    history[54] = ("0.1.53", SRD_2024_WIZARD_PREVIOUS_023_RULESET);
    history[55] = ("0.1.54", SRD_2024_WIZARD_PREVIOUS_024_RULESET);
    history[56] = (
        "0.1.55",
        "0987f467324ee671435e9649a1b791575ab5b659b50a170191742657460e04fd",
    );
    history[57] = (
        "0.1.56",
        "d637a5db7071b7801d806246aa592b23bd8de2ffe6a51d48bf82f257412f40e4",
    );
    history[58] = (
        "0.1.57",
        "6d7df35d6c06b88fe8b17fdca9eb9efac6bd5ea95a92786cf4abbb41b9772bc8",
    );
    history[59] = (
        "0.1.58",
        "fb8591188c6037582272a79e0e057e9be5431fbce5aba15b2b136e1135fd2a83",
    );
    history[60] = (
        "0.1.59",
        "621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe",
    );
    history[61] = (
        "0.1.60",
        "3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57",
    );
    history[62] = (
        "0.1.61",
        "ee2e6bd62eb838f4d7f672a3949cf76e2fe2667eb0f071ec55bf452cf1eef0e5",
    );
    history[63] = (
        "0.1.62",
        "f0306f34d6592ab0df9e3359dfc2ec8f189dd1abf77611de1d731b944723a084",
    );
    history[64] = (
        "0.1.63",
        "0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb",
    );
    history
};

pub(crate) fn previous_srd_campaign_fingerprint(
    campaign: &LoadedCampaign,
    ruleset: &str,
) -> String {
    if campaign.manifest.id == "srd-2014-wizard"
        && campaign.fingerprint == SRD_2014_WIZARD_CAMPAIGN
        && ruleset == "87cb8b95f031e4b4ca955e33046d03e3de16edae600b7d8720bd9dcf80a3574d"
    {
        return SRD_2014_WIZARD_PREVIOUS_012_CAMPAIGN.to_owned();
    }
    if campaign.manifest.id == "srd-2014-wizard" && campaign.fingerprint == SRD_2014_WIZARD_CAMPAIGN
    {
        if ruleset == SRD_2014_WIZARD_PREVIOUS_RULESET {
            return SRD_2014_WIZARD_PREVIOUS_CAMPAIGN.to_owned();
        }
        if ruleset == SRD_2014_WIZARD_PREVIOUS_STANDALONE_RULESET {
            return SRD_2014_WIZARD_PREVIOUS_CAMPAIGN.to_owned();
        }
        if ruleset == SRD_2014_WIZARD_OLDER_RULESET {
            return SRD_2014_WIZARD_OLDER_CAMPAIGN.to_owned();
        }
        if let Some((version, _)) = SRD_2014
            .iter()
            .find(|(_, previous_ruleset)| *previous_ruleset == ruleset)
            && let Some((_, fingerprint)) = SRD_2014_WIZARD_PREVIOUS_CAMPAIGNS
                .iter()
                .find(|(previous_version, _)| *previous_version == *version)
        {
            return (*fingerprint).to_owned();
        }
    }
    if let Some(fingerprint) = recent_srd_2024_wizard_campaign_predecessor(campaign, ruleset) {
        return fingerprint;
    }
    if campaign.manifest.id == "srd-2024-wizard"
        && campaign.fingerprint == SRD_2024_WIZARD_CAMPAIGN
        && let Some(index) = SRD_2024
            .iter()
            .position(|(_, fingerprint)| *fingerprint == ruleset)
        && let Some(fingerprint) = SRD_2024_WIZARD_PREVIOUS_CAMPAIGNS.get(index)
    {
        return (*fingerprint).to_owned();
    }
    // A standalone ruleset release may have no paired Wizard campaign release.
    campaign.fingerprint_with_ruleset(ruleset)
}

fn recent_srd_2024_wizard_campaign_predecessor(
    campaign: &LoadedCampaign,
    ruleset: &str,
) -> Option<String> {
    if campaign.manifest.id != "srd-2024-wizard" || campaign.fingerprint != SRD_2024_WIZARD_CAMPAIGN
    {
        return None;
    }
    SRD_2024_WIZARD_RECENT_PREVIOUS_CAMPAIGNS
        .iter()
        .find(|(previous_ruleset, _)| *previous_ruleset == ruleset)
        .map(|(_, fingerprint)| (*fingerprint).to_owned())
}

pub(crate) type SrdFingerprints = &'static [(&'static str, &'static str)];

fn previous_srd_2024_embedded_fingerprints(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<SrdFingerprints> {
    if id != "storyforge.dnd5e-2024-srd" {
        return None;
    }

    let prefix_length = match (
        ruleset.manifest.version.as_str(),
        ruleset.fingerprint.as_str(),
    ) {
        ("0.1.44", "f6299f91878ec8950f756cb1475bd43efe8f3a95db112eaeeddd159297d353bb") => {
            return Some(&SRD_2024[..45]);
        }
        ("0.1.48", "593ead04492cb1f1497b8bca117f531daa5da7a4cdce91a1c0e4cb34e0fd3ab9")
        | ("0.1.49", "92b00127adc226fd891d8938d0bea6ddbf850ae6d0d92caf441cd0cedb6036fc")
        | ("0.1.58", "fb8591188c6037582272a79e0e057e9be5431fbce5aba15b2b136e1135fd2a83") => 59,
        ("0.1.50", "381eb1952179efe1346cdbc5a89e3ec956419e7b176cecc32704c7abac1eef75") => 51,
        ("0.1.51", "d25e2b34c12906b3ae490445be6081e79cebcb9ca3372fd625a02eb73824745f") => 52,
        ("0.1.52", "62b516531da79f643d0d7de877def5200209415adee098e0acb3ba0bb81af800") => 53,
        ("0.1.53", "f41366ea36c0d16bf148a58a68c41197fe5011ea9ac392e29e2fef241b332e61") => 54,
        ("0.1.54", "a1b873ae61ed1a267cbd886333110919689a22c1f3b6e7c862e29eb6098eedcd") => 55,
        ("0.1.55", "0987f467324ee671435e9649a1b791575ab5b659b50a170191742657460e04fd") => 56,
        ("0.1.59", "621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe") => 60,
        ("0.1.60", "3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57") => 61,
        ("0.1.61", "ee2e6bd62eb838f4d7f672a3949cf76e2fe2667eb0f071ec55bf452cf1eef0e5") => 62,
        ("0.1.64", "b2a231a9c89c5e724840f80c1f47836c337c6c2b9b553e124638fca9b9f58af7") => 65,
        _ => return None,
    };

    Some(&SRD_2024_WIZARD_EMBEDDED_PREVIOUS_RULESETS[..prefix_length])
}

pub(crate) fn previous_srd_fingerprints(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<SrdFingerprints> {
    if let Some(previous) = previous_srd_2024_embedded_fingerprints(id, ruleset) {
        return Some(previous);
    }
    let (previous, current_version, current_fingerprint): (SrdFingerprints, &str, &str) = match id {
        "storyforge.dnd5e-2014-srd" => (
            &SRD_2014,
            "0.1.42",
            "6471396b11427f9ace60aa7932d81dd71837f772303519d7228c3ab70bf5ef97",
        ),
        "storyforge.dnd5e-2024-srd" => (
            &SRD_2024_STANDALONE_PREVIOUS_RULESETS,
            "0.1.68",
            "968c7734438442c61bac3cd1ec2367ea445d1ced9eb0b7837492b80e23f97147",
        ),
        _ => return None,
    };
    if ruleset.manifest.version == current_version && ruleset.fingerprint == current_fingerprint {
        return Some(previous);
    }
    let index = previous.iter().position(|(version, fingerprint)| {
        ruleset.manifest.version == *version && ruleset.fingerprint == *fingerprint
    })?;
    (index >= 3).then_some(&previous[..index])
}
