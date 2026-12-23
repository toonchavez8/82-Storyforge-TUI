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
    if current_version == "1.4-storyforge.140" {
        if previous_version == "1.4-storyforge.139" {
            return envelope.ruleset_fingerprint
                == "58482c8330a983749f4772de7f60739f959bd4c1f8e4d947409c76269017ba76"
                && envelope.content_fingerprint
                    == "b5bb9dc51cc5d35f4c2efc497045c6c3ee5e67cdd0d2919ae31f4390e9ec298a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.139");
    }
    if current_version == "1.4-storyforge.139" {
        if previous_version == "1.4-storyforge.138" {
            return envelope.ruleset_fingerprint
                == "af00eb8cb3f189b6871594ed8a010144fa8fe65a99b65ce6a9c27d40f24f2b52"
                && envelope.content_fingerprint
                    == "712e22c1a8c8fc9361a2914b4f1744901dc6c090f130935d87887cf4228606d5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.138");
    }
    if current_version == "1.4-storyforge.138" {
        if previous_version == "1.4-storyforge.137" {
            return envelope.ruleset_fingerprint
                == "621df74abf2c5e455b179b2ce9e450eb01c8d7e994f08de71a9117564e9be118"
                && envelope.content_fingerprint
                    == "1eee975ea6847fb4ae932a2affda18f4752adc7b4223997fa8167b273798224d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.137");
    }
    if current_version == "1.4-storyforge.137" {
        if previous_version == "1.4-storyforge.136" {
            return envelope.ruleset_fingerprint
                == "8a8b47b9d75171ce6141a54777b26eb4d52fb26d7b264912ee92331618349562"
                && envelope.content_fingerprint
                    == "0f4d0ada6b49e5d607c6879a19c602999178cc452068fa8247c90b37d862bb4c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.136");
    }
    if current_version == "1.4-storyforge.125" {
        if previous_version == "1.4-storyforge.124" {
            return envelope.ruleset_fingerprint
                == "1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e"
                && envelope.content_fingerprint
                    == "ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.124");
    }
    if current_version == "1.4-storyforge.136" {
        if previous_version == "1.4-storyforge.135" {
            return envelope.ruleset_fingerprint
                == "fa52bc21d2250da17912a9167af27f84dd1490cb64bb29697fb723a1d322c7e4"
                && envelope.content_fingerprint
                    == "ad52409f40a3c8209d061e7c4aaad4908163facdd3230b4d558caedb2cc62080";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.135");
    }
    if current_version == "1.4-storyforge.135" {
        if previous_version == "1.4-storyforge.134" {
            return envelope.ruleset_fingerprint
                == "b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514"
                && envelope.content_fingerprint
                    == "ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.134");
    }
    if current_version == "1.4-storyforge.134" {
        if previous_version == "1.4-storyforge.133" {
            return envelope.ruleset_fingerprint
                == "02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756"
                && envelope.content_fingerprint
                    == "583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.133");
    }
    if current_version == "1.4-storyforge.133" {
        if previous_version == "1.4-storyforge.132" {
            return envelope.ruleset_fingerprint
                == "6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1"
                && envelope.content_fingerprint
                    == "47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.132");
    }
    if current_version == "1.4-storyforge.132" {
        if previous_version == "1.4-storyforge.131" {
            return envelope.ruleset_fingerprint
                == "95d00eadcc6c5d18040d6bb92dee8a17b9cc137223637551819449d14d57a8a9"
                && envelope.content_fingerprint
                    == "a7918be3bdb1d2245250d4b258822a7cb3df3907da73889cd2457ea07df7c339";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.131");
    }
    if current_version == "1.4-storyforge.131" {
        if previous_version == "1.4-storyforge.130" {
            return envelope.ruleset_fingerprint
                == "46b8dc826ac8fb8964abfc8547b772abffe42043bc07c9151a89e1654b0c8361"
                && envelope.content_fingerprint
                    == "89e73cf5f7b4324a4a55463eb62e909144fb7e941fac8113998d4281befe739a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.130");
    }
    if current_version == "1.4-storyforge.130" {
        if previous_version == "1.4-storyforge.129" {
            return envelope.ruleset_fingerprint
                == "b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace"
                && envelope.content_fingerprint
                    == "bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.129");
    }
    if current_version == "1.4-storyforge.129" {
        if previous_version == "1.4-storyforge.128" {
            return envelope.ruleset_fingerprint
                == "1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024"
                && envelope.content_fingerprint
                    == "dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.128");
    }
    if current_version == "1.4-storyforge.128" {
        if previous_version == "1.4-storyforge.127" {
            return envelope.ruleset_fingerprint
                == "925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a"
                && envelope.content_fingerprint
                    == "c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.127");
    }
    if current_version == "1.4-storyforge.127" {
        if previous_version == "1.4-storyforge.126" {
            return envelope.ruleset_fingerprint
                == "6e21e4f6505c0881fe1315e1f61a42e5d6cb8a4a278d470e446de87bba137e89"
                && envelope.content_fingerprint
                    == "3032a643da425404f7a0411780ae082a516b0f65bf30b3df34f0c016fef38039";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.126");
    }
    if current_version == "1.4-storyforge.126" {
        if previous_version == "1.4-storyforge.125" {
            return envelope.ruleset_fingerprint
                == "adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52"
                && envelope.content_fingerprint
                    == "c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.125");
    }
    if current_version == "1.4-storyforge.125" {
        if previous_version == "1.4-storyforge.124" {
            return envelope.ruleset_fingerprint
                == "1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e"
                && envelope.content_fingerprint
                    == "ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.124");
    }
    if current_version == "1.4-storyforge.124" {
        if previous_version == "1.4-storyforge.123" {
            return envelope.ruleset_fingerprint
                == "1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13"
                && envelope.content_fingerprint
                    == "26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.123");
    }
    if current_version == "1.4-storyforge.123" {
        if previous_version == "1.4-storyforge.122" {
            return envelope.ruleset_fingerprint
                == "9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56"
                && envelope.content_fingerprint
                    == "34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.122");
    }
    if current_version == "1.4-storyforge.122" {
        if previous_version == "1.4-storyforge.121" {
            return envelope.ruleset_fingerprint
                == "9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56"
                && envelope.content_fingerprint
                    == "34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.121");
    }
    if current_version == "1.4-storyforge.121" {
        if previous_version == "1.4-storyforge.120" {
            return envelope.ruleset_fingerprint
                == "f1001d7afca80a4d1359791e539d495487f9c499ff9780ddefa975629d788255"
                && envelope.content_fingerprint
                    == "afe03869f0edfedaeb0b2d4b1de94174d936955d56e6d5b5e867e6af77f44200";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.120");
    }
    if current_version == "1.4-storyforge.120" {
        if previous_version == "1.4-storyforge.119" {
            return envelope.ruleset_fingerprint
                == "5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e"
                && envelope.content_fingerprint
                    == "54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.119");
    }
    if current_version == "1.4-storyforge.119" {
        if previous_version == "1.4-storyforge.118" {
            return envelope.ruleset_fingerprint
                == "c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1"
                && envelope.content_fingerprint
                    == "9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.118");
    }
    if current_version == "1.4-storyforge.118" {
        if previous_version == "1.4-storyforge.117" {
            return envelope.ruleset_fingerprint
                == "4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd"
                && envelope.content_fingerprint
                    == "5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.117");
    }
    false
}
