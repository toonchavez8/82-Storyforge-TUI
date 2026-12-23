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
    if current_version == "1.4-storyforge.117" {
        if previous_version == "1.4-storyforge.116" {
            return envelope.ruleset_fingerprint
                == "d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793"
                && envelope.content_fingerprint
                    == "b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.116");
    }
    if current_version == "1.4-storyforge.116" {
        if previous_version == "1.4-storyforge.115" {
            return envelope.ruleset_fingerprint
                == "faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed"
                && envelope.content_fingerprint
                    == "40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.115");
    }
    if current_version == "1.4-storyforge.115" {
        if previous_version == "1.4-storyforge.114" {
            return envelope.ruleset_fingerprint
                == "51b9db01e16458a1fb899d8cd5956d1f6f669ccef8e35ae8ab14fb15aeabbff6"
                && envelope.content_fingerprint
                    == "6a12e397ef303d56c8d9676807bf3300e711e4c927dc61ab4992dbf60692461f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.114");
    }
    if current_version == "1.4-storyforge.114" {
        if previous_version == "1.4-storyforge.113" {
            return envelope.ruleset_fingerprint
                == "ffa847a223c87c2577eda7dbac56f4808b58303ef97b4fe60ab72548d6d8c1ba"
                && envelope.content_fingerprint
                    == "3aee006aa8ed55e599bf91b7db24774598f30697857de778dfded35cd121b8c2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.113");
    }
    if current_version == "1.4-storyforge.113" {
        if previous_version == "1.4-storyforge.112" {
            return envelope.ruleset_fingerprint
                == "6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb"
                && envelope.content_fingerprint
                    == "57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.112");
    }
    if current_version == "1.4-storyforge.112" {
        if previous_version == "1.4-storyforge.111" {
            return envelope.ruleset_fingerprint
                == "5c4b5b9b806f1a1240044dfc75ce79618052976ae8f3fc95e7606b66e6a29ce3"
                && envelope.content_fingerprint
                    == "9dc19a419ebdc7f863c702603ccda7227de4c95cac57f997737988dc77ddf584";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.111");
    }
    if current_version == "1.4-storyforge.111" {
        if previous_version == "1.4-storyforge.110" {
            return envelope.ruleset_fingerprint
                == "f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9"
                && envelope.content_fingerprint
                    == "82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.110");
    }
    if current_version == "1.4-storyforge.110" {
        if previous_version == "1.4-storyforge.109" {
            return envelope.ruleset_fingerprint
                == "3f53f4b0cd0e3aa64bae77bcb2a90c450a6dd6d56279043ddcbd7a88ff4fe31c"
                && envelope.content_fingerprint
                    == "c4bb13169234097b6d3430a0d42bdc48eb936525f22a134c774b590165acc25b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.109");
    }
    if current_version == "1.4-storyforge.109" {
        if previous_version == "1.4-storyforge.108" {
            return envelope.ruleset_fingerprint
                == "5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97"
                && envelope.content_fingerprint
                    == "bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.108");
    }
    if current_version == "1.4-storyforge.108" {
        if previous_version == "1.4-storyforge.107" {
            return envelope.ruleset_fingerprint
                == "d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d"
                && envelope.content_fingerprint
                    == "5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.107");
    }
    if current_version == "1.4-storyforge.107" {
        if previous_version == "1.4-storyforge.106" {
            return envelope.ruleset_fingerprint
                == "8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9"
                && envelope.content_fingerprint
                    == "da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.106");
    }
    if current_version == "1.4-storyforge.106" {
        if previous_version == "1.4-storyforge.105" {
            return envelope.ruleset_fingerprint
                == "9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a"
                && envelope.content_fingerprint
                    == "352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.105");
    }
    if current_version == "1.4-storyforge.105" {
        if previous_version == "1.4-storyforge.104" {
            return envelope.ruleset_fingerprint
                == "088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc"
                && envelope.content_fingerprint
                    == "f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.104");
    }
    if current_version == "1.4-storyforge.104" {
        if previous_version == "1.4-storyforge.103" {
            return envelope.ruleset_fingerprint
                == "c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df"
                && envelope.content_fingerprint
                    == "dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.103");
    }
    if current_version == "1.4-storyforge.103" {
        if previous_version == "1.4-storyforge.102" {
            return envelope.ruleset_fingerprint
                == "99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9"
                && envelope.content_fingerprint
                    == "5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.102");
    }
    if current_version == "1.4-storyforge.102" {
        if previous_version == "1.4-storyforge.101" {
            return envelope.ruleset_fingerprint
                == "851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19"
                && envelope.content_fingerprint
                    == "d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.101");
    }
    if current_version == "1.4-storyforge.101" {
        if previous_version == "1.4-storyforge.100" {
            return envelope.ruleset_fingerprint
                == "e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339"
                && envelope.content_fingerprint
                    == "f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.100");
    }
    if current_version == "1.4-storyforge.100" {
        if previous_version == "1.4-storyforge.99" {
            return envelope.ruleset_fingerprint
                == "56f58aa6b1e9c62ad213b515254c39daf4901d70dfa80479bf75a77374f57301"
                && envelope.content_fingerprint
                    == "4b1a64cc3eed6d82d4acdc552242eebcb0cd5e1ae8c8edbd69ccf53de7dd9ea7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.99");
    }
    if current_version == "1.4-storyforge.99" {
        if previous_version == "1.4-storyforge.98" {
            return envelope.ruleset_fingerprint
                == "6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d"
                && envelope.content_fingerprint
                    == "c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.98");
    }
    if current_version == "1.4-storyforge.98" {
        if previous_version == "1.4-storyforge.97" {
            return envelope.ruleset_fingerprint
                == "a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28"
                && envelope.content_fingerprint
                    == "cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.97");
    }
    if current_version == "1.4-storyforge.97" {
        if previous_version == "1.4-storyforge.96" {
            return envelope.ruleset_fingerprint
                == "6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94"
                && envelope.content_fingerprint
                    == "7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.96");
    }
    if current_version == "1.4-storyforge.96" {
        if previous_version == "1.4-storyforge.95" {
            return envelope.ruleset_fingerprint
                == "d3f1880dac36be0f3633b089eb5acf06a24a830e20222943c1a195ba3aa923ff"
                && envelope.content_fingerprint
                    == "bbda273cad60dc1e855accac894310a3e0d0ca15d4ca3d9c6a65b6cb50496985";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.95");
    }
    if current_version == "1.4-storyforge.95" {
        if previous_version == "1.4-storyforge.94" {
            return envelope.ruleset_fingerprint
                == "b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807"
                && envelope.content_fingerprint
                    == "357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.94");
    }
    if current_version == "1.4-storyforge.94" {
        if previous_version == "1.4-storyforge.93" {
            return envelope.ruleset_fingerprint
                == "17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0"
                && envelope.content_fingerprint
                    == "79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.93");
    }
    false
}
