//! Exact published fingerprints for this range of Academy releases.

use super::{SaveEnvelope, is_compatible_academy_release};

#[expect(
    clippy::too_many_lines,
    reason = "published fingerprint pairs are kept together for auditability"
)]
pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version == "1.4-storyforge.212" {
        if previous_version == "1.4-storyforge.211" {
            return envelope.ruleset_fingerprint
                == "9f487ad76502b2212c8f239a9ed4bf2f334ca9462a5db8690aecebec5b6574f7"
                && envelope.content_fingerprint
                    == "6a2251ff0a657a4cf9a2f1b4f76bdf043368044b25b26a5806309cfe3116a293";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.211");
    }
    if current_version == "1.4-storyforge.211" {
        if previous_version == "1.4-storyforge.210" {
            return envelope.ruleset_fingerprint
                == "4a3caf1257fc602f36c54ed6350a83a65a1ba55d3ce7f1b10d3e644f76d4528c"
                && envelope.content_fingerprint
                    == "a54f97b551aad7826d9a429c1814defd5c0ecc343374ee12fda5847c6358fe6e";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.210");
    }
    if current_version == "1.4-storyforge.210" {
        if previous_version == "1.4-storyforge.209" {
            return envelope.ruleset_fingerprint
                == "dd494c14d67e8eace8e667f60d7e678eb50fecdbe5bac642f4a362d0de4699f0"
                && envelope.content_fingerprint
                    == "9aa34984c3555469c1babf7a3798ddd5fcd14be174ea3a1f9c20ee2675c7cdd5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.209");
    }
    if current_version == "1.4-storyforge.209" {
        if previous_version == "1.4-storyforge.208" {
            return envelope.ruleset_fingerprint
                == "4f9975d8a1c3bdefc5955e362a210478caef591b517247c86f620bbc2e36d6d0"
                && envelope.content_fingerprint
                    == "c195ba17e7e38f0ae92f8d1a309aa375d06ca25a83f57f507878cde3aa37a70d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.208");
    }
    if current_version == "1.4-storyforge.208" {
        if previous_version == "1.4-storyforge.207" {
            return envelope.ruleset_fingerprint
                == "7a9798aa531eb7cdbb6dd26ac730ad29fc8e4fa26165db676366880c1cb867a8"
                && envelope.content_fingerprint
                    == "953160ebf9c7a494fb4a090a0e618f7e2c301f60b482efeca2bf17fcf6b54bec";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.207");
    }
    if current_version == "1.4-storyforge.207" {
        if previous_version == "1.4-storyforge.206" {
            return envelope.ruleset_fingerprint
                == "0948235f65009698b600fc2085105f3c3605e78128a97bffc16618e67f1b7a1e"
                && envelope.content_fingerprint
                    == "260afacae7648b225069fc180c3cd48f15100ee9ea7a3193b9170df141508a8b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.206");
    }
    if current_version == "1.4-storyforge.206" {
        if previous_version == "1.4-storyforge.205" {
            return envelope.ruleset_fingerprint
                == "7597074a4a410fa707f9099228b043bd1eb159f0214720443e723ac9c56ba104"
                && envelope.content_fingerprint
                    == "ce3612bf6130fc0471165ccf3a98cfc7fa157c027cd0d974f42c68702716e8d7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.205");
    }
    if current_version == "1.4-storyforge.205" {
        if previous_version == "1.4-storyforge.204" {
            return envelope.ruleset_fingerprint
                == "3dad0d41353e90d813302de1034f472fb024220c1793444e0b9144e495f5625e"
                && envelope.content_fingerprint
                    == "6dda1285a526ea10da4c31ec2b3cd985f14eaca2abbe884f33346aa77028bffd";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.204");
    }
    if current_version == "1.4-storyforge.204" {
        if previous_version == "1.4-storyforge.203" {
            return envelope.ruleset_fingerprint
                == "b58fa8f62e896a473475b52f21a6394d1655f17775a6f418dd962ce7bde52c23"
                && envelope.content_fingerprint
                    == "c1caf8c1e7a1d4d7dfc780ece24a488d06ba913852174f8bc4d6b88036c4e79b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.203");
    }
    if current_version == "1.4-storyforge.203" {
        if previous_version == "1.4-storyforge.202" {
            return envelope.ruleset_fingerprint
                == "d83a1a2ee68dabd7b86574756afd9d9c5af87444c949b2c2d7c83f00a09b6db7"
                && envelope.content_fingerprint
                    == "b980d3d94d7a294fbec97a4bf77f53347f7924499f35d0269d093e810be4e177";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.202");
    }
    if current_version == "1.4-storyforge.202" {
        if previous_version == "1.4-storyforge.201" {
            return envelope.ruleset_fingerprint
                == "5d6030aa99eb2828b749dddbcd90215743f62afc74f9b2930e7bacdd4764e601"
                && envelope.content_fingerprint
                    == "3309e3f6662bac47b9f4183f3e72f33b875df41172f241894d3a363efde63f95";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.201");
    }
    if current_version == "1.4-storyforge.201" {
        if previous_version == "1.4-storyforge.200" {
            return envelope.ruleset_fingerprint
                == "5d6030aa99eb2828b749dddbcd90215743f62afc74f9b2930e7bacdd4764e601"
                && envelope.content_fingerprint
                    == "3309e3f6662bac47b9f4183f3e72f33b875df41172f241894d3a363efde63f95";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.200");
    }
    if current_version == "1.4-storyforge.200" {
        if previous_version == "1.4-storyforge.199" {
            return envelope.ruleset_fingerprint
                == "5d6030aa99eb2828b749dddbcd90215743f62afc74f9b2930e7bacdd4764e601"
                && envelope.content_fingerprint
                    == "3309e3f6662bac47b9f4183f3e72f33b875df41172f241894d3a363efde63f95";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.199");
    }
    if current_version == "1.4-storyforge.199" {
        if previous_version == "1.4-storyforge.198" {
            return envelope.ruleset_fingerprint
                == "f786adc0099a5940df137d0ce798a1f7fae314d30dba4e8d2b9e9182bfd952f6"
                && envelope.content_fingerprint
                    == "c256416e96b66d073f04255ae3b32f44405d98075d8f326e42b377143637e2db";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.198");
    }
    if current_version == "1.4-storyforge.198" {
        if previous_version == "1.4-storyforge.197" {
            return envelope.ruleset_fingerprint
                == "1011bd677d354c43f5384d9b812990e44817e3b15d5a40f8c4f9733923257b25"
                && envelope.content_fingerprint
                    == "079b10b2f58b30305bceb1331a933f4e672a52af50640df0488cd270d7975557";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.197");
    }
    if current_version == "1.4-storyforge.197" {
        if previous_version == "1.4-storyforge.196" {
            return envelope.ruleset_fingerprint
                == "4d30719439fab62a82ddd166ec6b70fb838e3cc642bc4aa4d5942f071a00bed0"
                && envelope.content_fingerprint
                    == "2508099915eb622937529189c1ea4a9ef4c453d78c6ec608df97e7b4dcefc4c7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.196");
    }
    if current_version == "1.4-storyforge.196" {
        if previous_version == "1.4-storyforge.195" {
            return envelope.ruleset_fingerprint
                == "6a40368e30e3a966336aa8f9e921816fa9fe5d58ac8a96e7e4b86d94c451e239"
                && envelope.content_fingerprint
                    == "f0ddcadf214e4e26a6395654f78a4f7f220f534c6e4d59e4de721792eab20fa0";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.195");
    }
    if current_version == "1.4-storyforge.195" {
        if previous_version == "1.4-storyforge.194" {
            return envelope.ruleset_fingerprint
                == "c03587f65f687aee6ff66548272ad5441a61a83a50fba884b7fdc7a6091b13f5"
                && envelope.content_fingerprint
                    == "f7e745767a8ced05cb9e84a20f6a0af20380badba3bdd4598e9bd4f85226b3ca";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.194");
    }
    if current_version == "1.4-storyforge.194" {
        if previous_version == "1.4-storyforge.193" {
            return envelope.ruleset_fingerprint
                == "de92c90114dd78ba3d8a57f97722b648940ba9e2a483933575fc9f7d00bd85dd"
                && envelope.content_fingerprint
                    == "b14948c2be800474f6f218c5d104bd2563d9782c701a8c46cbf4984c8a551061";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.193");
    }
    if current_version == "1.4-storyforge.193" {
        if previous_version == "1.4-storyforge.192" {
            return envelope.ruleset_fingerprint
                == "1bb4989388b62c6b7f61fecc38a63ab45636e0c47fe4c268838d759f9130b86e"
                && envelope.content_fingerprint
                    == "db608662ba8836a1cac99fc9e5f654c3a3dc96577f264c56e9e690a97092ac22";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.192");
    }
    if current_version == "1.4-storyforge.192" {
        if previous_version == "1.4-storyforge.191" {
            return envelope.ruleset_fingerprint
                == "a5f38be79a6ca0b8be7b5faf71c64c3447d257730a5fa19ffe17e091d0af8255"
                && envelope.content_fingerprint
                    == "fdbde4224778f4dc36e48783d72fd01203174410e80e56a4be429f82bace73ab";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.191");
    }
    if current_version == "1.4-storyforge.191" {
        if previous_version == "1.4-storyforge.190" {
            return envelope.ruleset_fingerprint
                == "94633ee594255602481fae5a16ea07f565391d8da5a71982a5f094ea63d9b59b"
                && envelope.content_fingerprint
                    == "e7ec02dbdda8f0a77a6a44180036d5152ebf4afbb9c64c6f57626317f35a870b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.190");
    }
    if current_version == "1.4-storyforge.190" {
        if previous_version == "1.4-storyforge.189" {
            return envelope.ruleset_fingerprint
                == "21c869844b9ecfb4b2d4cbce8869409fc3bae116e3b403d27f6ceead30fbc2f4"
                && envelope.content_fingerprint
                    == "4b19b8b84a203c76adaa3f5cc2a63c4eca53cf9256ec94f480eb9e1d16a4791f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.189");
    }
    if current_version == "1.4-storyforge.189" {
        if previous_version == "1.4-storyforge.188" {
            return envelope.ruleset_fingerprint
                == "f986f650a85edcd39067069ff33472addf4c922064b697bd796b6e7f4f9e4deb"
                && envelope.content_fingerprint
                    == "d178a3514e4fc085461671aee9dc29f86474fa11c2c0b09d6e055c8a62e36cfe";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.188");
    }
    false
}
