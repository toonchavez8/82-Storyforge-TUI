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
    if current_version == "1.4-storyforge.241" {
        if previous_version == "1.4-storyforge.240" {
            return envelope.ruleset_fingerprint
                == "671cf9c5e5e1889e61cbd762301d93b47cb6422d51244dec667eb67f282d16c8"
                && envelope.content_fingerprint
                    == "cd3176659ff7fa12d533959714a6e0328e12b616b57609d460ce0fd10c7e7670";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.240");
    }
    if current_version == "1.4-storyforge.240" {
        if previous_version == "1.4-storyforge.239" {
            return envelope.ruleset_fingerprint
                == "88f7c87111319bf21c33966e1ca948b2fa66a135c711a22e7f961e956701c9ec"
                && envelope.content_fingerprint
                    == "db5aaf2d8b6268d5eea40e243c5c072421601c23274420dcd04e40b7c113dd1a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.239");
    }
    if current_version == "1.4-storyforge.239" {
        if previous_version == "1.4-storyforge.238" {
            return envelope.ruleset_fingerprint
                == "26e04ecf287c16e5653594d7e0b588ccef1aefed8cc775f17892bc5985f50c81"
                && envelope.content_fingerprint
                    == "c863a1e7ddafc1fa27546e02a1c5254ac2808d3dc856e08de75a644250640c70";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.238");
    }
    if current_version == "1.4-storyforge.238" {
        if previous_version == "1.4-storyforge.237" {
            return envelope.ruleset_fingerprint
                == "856b0fd379cff6d7f7826f218e8829b7cc1cc934fad0fed7e58cbc321d06fb31"
                && envelope.content_fingerprint
                    == "3e9318e150bda5c595d961115958acca5dc1b3bd37cf28b71f520ed8a13a421b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.237");
    }
    if current_version == "1.4-storyforge.237" {
        if previous_version == "1.4-storyforge.236" {
            return envelope.ruleset_fingerprint
                == "48bbd2e9fa543b9621556c1832f79ceec67b80f71f3eb16503880aa187a11599"
                && envelope.content_fingerprint
                    == "caf589ebe0c644f0065b8598df9eae4a88e15831fac9507971485db1881df3be";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.236");
    }
    if current_version == "1.4-storyforge.236" {
        if previous_version == "1.4-storyforge.235" {
            return envelope.ruleset_fingerprint
                == "a44d8b2c5490c4500168345cb089d64192f98043532bc352aac1ce3a83b81690"
                && envelope.content_fingerprint
                    == "9aa401bf19c52b4e233ede81365aa7b5b302880c570a519dc64c4f698a320d64";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.235");
    }
    if current_version == "1.4-storyforge.235" {
        if previous_version == "1.4-storyforge.234" {
            return envelope.ruleset_fingerprint
                == "41bacc54ff76870914d912bd3761c983dc2b0a962695ca19792c7987d5649cfa"
                && envelope.content_fingerprint
                    == "339a22ca2309e8e9d4360cf7ac76b14b86c2535e0ef03efd7ebd3cc2bf65f775";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.234");
    }
    if current_version == "1.4-storyforge.234" {
        if previous_version == "1.4-storyforge.233" {
            return envelope.ruleset_fingerprint
                == "009ebed16abe850cfcc1f7f5776dfa0684f2c68e07fb64cff832088a4a127f51"
                && envelope.content_fingerprint
                    == "b84ba7996ef1550adcfb8e66f3afadb04f70b4755291fb1716160ff39e3dfb08";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.233");
    }
    if current_version == "1.4-storyforge.233" {
        if previous_version == "1.4-storyforge.232" {
            return envelope.ruleset_fingerprint
                == "962ce3fd3e44543a257ecbf1ba45d30996987b5f369522c73003e7b9cc8cfed6"
                && envelope.content_fingerprint
                    == "e120360a2ed83266a4a0ea6482a911a829510106b20b7889f9d720ace3944513";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.232");
    }
    if current_version == "1.4-storyforge.232" {
        if previous_version == "1.4-storyforge.231" {
            return envelope.ruleset_fingerprint
                == "e728c7cdbbbc5dc57c03a756975491f868c6ebb00f0bedc5d40cbd2fe053d238"
                && envelope.content_fingerprint
                    == "607472e3e5ce11f00c21cf6a84ebbb69359bba9fba88b225a7fc56b0b09c12d9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.231");
    }
    if current_version == "1.4-storyforge.231" {
        if previous_version == "1.4-storyforge.230" {
            return envelope.ruleset_fingerprint
                == "a2286bd647b94ae9d6dbbe21bad051d85c7ca82c9b57da7f515389f4194ef717"
                && envelope.content_fingerprint
                    == "6ed14853c4ee0a77afe377e4df3896794d7561ef5b6f75f9f1b4eb2a53d81088";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.230");
    }
    if current_version == "1.4-storyforge.230" {
        if previous_version == "1.4-storyforge.229" {
            return envelope.ruleset_fingerprint
                == "062500d607b44266ece84e29a2eb4ac65a9762fa71b42a9bf7323fccafb06d02"
                && envelope.content_fingerprint
                    == "acc38020869d177596cccb657dbd5f6263542f78773299ad0d16f55ceb1c3f6c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.229");
    }
    if current_version == "1.4-storyforge.229" {
        if previous_version == "1.4-storyforge.228" {
            return envelope.ruleset_fingerprint
                == "9e39b668f0066e64ba338d5c2526d16238dca74f2c4f3f3fd41df7a42de62bed"
                && envelope.content_fingerprint
                    == "39677d22a24b2985e23d79fe61f19c9802d58fab78d53a032e90d3bf0954047d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.228");
    }
    if current_version == "1.4-storyforge.228" {
        if previous_version == "1.4-storyforge.227" {
            return envelope.ruleset_fingerprint
                == "58aab717c0132982b3a6e4c55f3ea87857a50420131f0a554a7d875b9158254f"
                && envelope.content_fingerprint
                    == "1def11d7f0c00a96018e09bafcb71ef08d4ff2771f8dfa035958def949469818";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.227");
    }
    if current_version == "1.4-storyforge.227" {
        if previous_version == "1.4-storyforge.226" {
            return envelope.ruleset_fingerprint
                == "3cb2bed5bb079680a66cbb1c41c2f200f5627c16771fad28806a8baacddc616f"
                && envelope.content_fingerprint
                    == "b427fccf6f7d5ada501cc817ff466a56c9eda64c3f5c8297ce1bf2f454cb7aaa";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.226");
    }
    if current_version == "1.4-storyforge.226" {
        if previous_version == "1.4-storyforge.225" {
            return envelope.ruleset_fingerprint
                == "8623d63b812089026c487c50ee0ff1b0cd71dae84f11ad0c31912774f9328853"
                && envelope.content_fingerprint
                    == "b95e9f37c53450c5b0063235296ffc51f6d0c37842b4697c322d7a6c375feace";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.225");
    }
    if current_version == "1.4-storyforge.225" {
        if previous_version == "1.4-storyforge.224" {
            return envelope.ruleset_fingerprint
                == "69c48710b5d005be1e7d892e706332655266f0c161dc0591235c66e3915509f"
                && envelope.content_fingerprint
                    == "a8cf183a58747cb2770480b9ba391aac2323dde4bf42d40e4ff5b6ddcb55cdc9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.224");
    }
    if current_version == "1.4-storyforge.224" {
        if previous_version == "1.4-storyforge.223" {
            return envelope.ruleset_fingerprint
                == "3fbe1c4a9babf6a811d312a9df0e85c57b4c4a698b05d420d1c33572708baada"
                && envelope.content_fingerprint
                    == "c29b07ede6b18c0d031d745fd628ad94e93927932e30214dad5306772bece89c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.223");
    }
    if current_version == "1.4-storyforge.223" {
        if previous_version == "1.4-storyforge.222" {
            return envelope.ruleset_fingerprint
                == "1665f2f02440455bde9c08c9ff34cc919718c92fe0fc4fa445eecafd10d068a1"
                && envelope.content_fingerprint
                    == "afc2bf0d71639b8192f64cf31ece3232d3c33f26aaca92743e79f212a5274afa";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.222");
    }
    if current_version == "1.4-storyforge.222" {
        if previous_version == "1.4-storyforge.221" {
            return envelope.ruleset_fingerprint
                == "c83e76ae8fdbbc318cb0318f02cae32b9f05e29bbbfb16fd056ac43158efcea1"
                && envelope.content_fingerprint
                    == "8c1d25507f98817ce680056c4b6f77fe9c3aa81e1fd6464c8a0b11b38ee5ace4";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.221");
    }
    if current_version == "1.4-storyforge.221" {
        if previous_version == "1.4-storyforge.220" {
            return envelope.ruleset_fingerprint
                == "35f38102a68633594ba78932b1919de4ee3b094666156da4216cff2fb21ea277"
                && envelope.content_fingerprint
                    == "9277563b0dbb3a40ea106563d7a0552bad7444ff341bb81f8871cbbeb95fb652";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.220");
    }
    if current_version == "1.4-storyforge.220" {
        if previous_version == "1.4-storyforge.219" {
            return envelope.ruleset_fingerprint
                == "359875191f579a1dece5612d8a19c935133f9465e7122e758765952b7ea0b515"
                && envelope.content_fingerprint
                    == "8e1d0a96bc96b75d3aebef7384adf5454e30f761823215d92c296996e057f9af";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.219");
    }
    if current_version == "1.4-storyforge.219" {
        if previous_version == "1.4-storyforge.218" {
            return envelope.ruleset_fingerprint
                == "c0cb6d59b5264223cfa849d838eb16b8a1d752ef4bc7425f8d92d8eadb5eeffc"
                && envelope.content_fingerprint
                    == "0348ef25ffbe714510c1427cd45fa7d0c8b4beab48f00d3453bc70c7556bd3fc";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.218");
    }
    if current_version == "1.4-storyforge.218" {
        if previous_version == "1.4-storyforge.217" {
            return envelope.ruleset_fingerprint
                == "fe596f46fdfaa0e43901ccf9981dbba9a5250cf27688122c81c14bc9ebc8cbbd"
                && envelope.content_fingerprint
                    == "bc8115eed79b3221fc9fdebca182c5560c91a19993618c206ef34623e643d3fc";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.217");
    }
    if current_version == "1.4-storyforge.217" {
        if previous_version == "1.4-storyforge.216" {
            return envelope.ruleset_fingerprint
                == "21c2ea4bdfdaa8653bf1b01ecdd313371789a567c2d4ae45bb31bacc12e05c96"
                && envelope.content_fingerprint
                    == "6d8c89d774227dd7b492a82d7a2b216cd35ded9156991360fefdca162abc4eda";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.216");
    }
    if current_version == "1.4-storyforge.216" {
        if previous_version == "1.4-storyforge.215" {
            return envelope.ruleset_fingerprint
                == "6f08560db187e42aaf676a0e1eb484fba7259065170fcfa6ff40671a86dec102"
                && envelope.content_fingerprint
                    == "f168e518ba6001286982f8c4acbde071ac4fbe8fdb777f94067b3f580279087b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.215");
    }
    if current_version == "1.4-storyforge.215" {
        if previous_version == "1.4-storyforge.214" {
            return envelope.ruleset_fingerprint
                == "1860f0e15234c4e01e0e469ab5bc59b8e6b95d861f43b9e8845c6c05b4bea895"
                && envelope.content_fingerprint
                    == "7a8d02e57165c56440fc4aea37e1acdc12475794800f73557ca6364038b217e0";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.214");
    }
    if current_version == "1.4-storyforge.214" {
        if previous_version == "1.4-storyforge.213" {
            return envelope.ruleset_fingerprint
                == "805ae1310191c114ec28459c1612c84e75b39b57ac43c9efeb82e4114056b230"
                && envelope.content_fingerprint
                    == "a017e29ab3778094a7ba839f074bd701a517813d949512da61da84adfe046eb9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.213");
    }
    if current_version == "1.4-storyforge.213" {
        if previous_version == "1.4-storyforge.212" {
            return envelope.ruleset_fingerprint
                == "ccf96a711b37672323904af5f2b99f2c76b85f5bcedebb69aa1bdf06fb135fc6"
                && envelope.content_fingerprint
                    == "8cc25a536c54b9de7ac4365c6e51005f5b9f876050f2100e64debfa9c958ceed";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.212");
    }
    false
}
