//! Published 2014 SRD fingerprints and campaign migration lineage.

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
const SRD_2014_WIZARD_PREVIOUS_CAMPAIGN: &str =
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

/// Resolves the exact prior campaign fingerprint for a published 2014 Wizard release.
pub(super) fn previous_campaign_fingerprint(
    campaign: &LoadedCampaign,
    ruleset: &str,
) -> Option<String> {
    if campaign.manifest.id != "srd-2014-wizard" || campaign.fingerprint != SRD_2014_WIZARD_CAMPAIGN
    {
        return None;
    }
    if ruleset == "87cb8b95f031e4b4ca955e33046d03e3de16edae600b7d8720bd9dcf80a3574d" {
        return Some(SRD_2014_WIZARD_PREVIOUS_012_CAMPAIGN.to_owned());
    }
    if ruleset == SRD_2014_WIZARD_PREVIOUS_RULESET
        || ruleset == SRD_2014_WIZARD_PREVIOUS_STANDALONE_RULESET
    {
        return Some(SRD_2014_WIZARD_PREVIOUS_CAMPAIGN.to_owned());
    }
    if ruleset == SRD_2014_WIZARD_OLDER_RULESET {
        return Some(SRD_2014_WIZARD_OLDER_CAMPAIGN.to_owned());
    }
    SRD_2014
        .iter()
        .find(|(_, previous_ruleset)| *previous_ruleset == ruleset)
        .and_then(|(version, _)| {
            SRD_2014_WIZARD_PREVIOUS_CAMPAIGNS
                .iter()
                .find(|(previous_version, _)| *previous_version == *version)
        })
        .map(|(_, fingerprint)| (*fingerprint).to_owned())
}

/// Returns exact earlier standalone 2014 SRD releases accepted by this pack.
pub(super) fn previous_fingerprints(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<super::SrdFingerprints> {
    if id != "storyforge.dnd5e-2014-srd" {
        return None;
    }
    let current_version = "0.1.42";
    let current_fingerprint = "6471396b11427f9ace60aa7932d81dd71837f772303519d7228c3ab70bf5ef97";
    if ruleset.manifest.version == current_version && ruleset.fingerprint == current_fingerprint {
        return Some(&SRD_2014);
    }
    let index = SRD_2014.iter().position(|(version, fingerprint)| {
        ruleset.manifest.version == *version && ruleset.fingerprint == *fingerprint
    })?;
    (index >= 3).then_some(&SRD_2014[..index])
}
