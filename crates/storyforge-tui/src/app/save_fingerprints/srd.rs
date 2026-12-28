//! Published D&D SRD fingerprints and campaign migration lineage.

use storyforge_content::LoadedCampaign;

const SRD_2014: [(&str, &str); 38] = [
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
];
pub(crate) const SRD_2024: [(&str, &str); 35] = [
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
];

pub(crate) const SRD_2024_WIZARD_CAMPAIGN: &str =
    "50d967c6cb3f319a15602267a51a393dc04fc76dec7ebf792a5fb23669267f7e";

// Each entry aligns with the same-index ruleset in `SRD_2024` and records the
// exact Wizard campaign fingerprint published with that ruleset release.
const SRD_2024_WIZARD_PREVIOUS_CAMPAIGNS: [&str; 35] = [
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
];

pub(crate) fn previous_srd_campaign_fingerprint(
    campaign: &LoadedCampaign,
    ruleset: &str,
) -> String {
    if campaign.manifest.id == "srd-2024-wizard"
        && campaign.fingerprint == SRD_2024_WIZARD_CAMPAIGN
        && let Some(index) = SRD_2024
            .iter()
            .position(|(_, fingerprint)| *fingerprint == ruleset)
    {
        return SRD_2024_WIZARD_PREVIOUS_CAMPAIGNS[index].to_owned();
    }
    campaign.fingerprint_with_ruleset(ruleset)
}

pub(crate) type SrdFingerprints = &'static [(&'static str, &'static str)];

pub(crate) fn previous_srd_fingerprints(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<SrdFingerprints> {
    let (previous, current_version, current_fingerprint): (SrdFingerprints, &str, &str) = match id {
        "storyforge.dnd5e-2014-srd" => (
            &SRD_2014,
            "0.1.38",
            "d2e8ad84c885d9abfb86ed69cf94ba2b738e37f2d66a350e54c63be142d379d3",
        ),
        "storyforge.dnd5e-2024-srd" => (
            &SRD_2024,
            "0.1.35",
            "92e5014e13d51320133688ac0002aecd91976f74b629f29300a4bc035ebf63e7",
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
