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
    if current_version == "1.4-storyforge.188" {
        if previous_version == "1.4-storyforge.187" {
            return envelope.ruleset_fingerprint
                == "b6534064690cfa54fe6de7ade9c77657d5cf20b02fb67355c075b7ef1ef26abf"
                && envelope.content_fingerprint
                    == "d394335c2d97bcc5bd6bb759579650738fb8a8618363bbff34c4d4790a4d18e0";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.187");
    }
    if current_version == "1.4-storyforge.187" {
        if previous_version == "1.4-storyforge.186" {
            return envelope.ruleset_fingerprint
                == "ec7f21ddc83c54f6c2f4c03024156629ae68dcccecebe0848b36ba48ad518ffb"
                && envelope.content_fingerprint
                    == "d4d7500b11f362dcf84906d7485d504e2af830960cad00de2cbb2f86c958485d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.186");
    }
    if current_version == "1.4-storyforge.186" {
        if previous_version == "1.4-storyforge.185" {
            return envelope.ruleset_fingerprint
                == "a621e4261785195668db9eeed4423766c2fab659bce0d7aa14e67ae52b881173"
                && envelope.content_fingerprint
                    == "30fa812cdd7ce12917d731972d0d6535c1edbadd4976b523b895de960c47c640";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.185");
    }
    if current_version == "1.4-storyforge.185" {
        if previous_version == "1.4-storyforge.184" {
            return envelope.ruleset_fingerprint
                == "37f44fa15cee8590a8db71bdc6363f827eb15bdcd907b6814ae8550830109ef9"
                && envelope.content_fingerprint
                    == "32f9012759bf3ae8905069fb128799cb1d8b067f25fdad754be2acb65e195523";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.184");
    }
    if current_version == "1.4-storyforge.184" {
        if previous_version == "1.4-storyforge.183" {
            return envelope.ruleset_fingerprint
                == "b429a967fff34bb39e257a11703c8f3af5dbde3c7b953ea2bbbc47e67c1322eb"
                && envelope.content_fingerprint
                    == "9e517cfd82882ba3d1878c498847c4b512c11c2dc652847835e704a1abd75df8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.183");
    }
    if current_version == "1.4-storyforge.183" {
        if previous_version == "1.4-storyforge.182" {
            return envelope.ruleset_fingerprint
                == "35654941f3efc8441c7415efb41ecc591759804f73777d1fff84f3a1c5b0c158"
                && envelope.content_fingerprint
                    == "0801aae239f7885876f5f2af50079242e721ffda1b74b9c6c0ddd10df35f4a3e";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.182");
    }
    if current_version == "1.4-storyforge.182" {
        if previous_version == "1.4-storyforge.181" {
            return envelope.ruleset_fingerprint
                == "261eeaca9d2f7ee5b3a5aeafb7d63794ddadd5cc30ed8ab897f3edb5467975b3"
                && envelope.content_fingerprint
                    == "76c56fd068f70263bb8a2cc83a8ecef02702f3008d5208c869076a0f034363c8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.181");
    }
    if current_version == "1.4-storyforge.181" {
        if previous_version == "1.4-storyforge.180" {
            return envelope.ruleset_fingerprint
                == "0e636baf0272577d3050c1d2c275de827d4fa765cc586a5c0a6947f71cb289cb"
                && envelope.content_fingerprint
                    == "ca808c331b17aed393616856fe9debd1fea5276c2e16e97879db5e048010697c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.180");
    }
    if current_version == "1.4-storyforge.180" {
        if previous_version == "1.4-storyforge.179" {
            return envelope.ruleset_fingerprint
                == "7a63706d1a9e0fdee3c06ca3d52eb2cc628e3cd3134e98b49822ccd2a27b"
                && envelope.content_fingerprint
                    == "046de789fd076c7230e2327e3c763eb9b19e8ccc04321bb9242b8c4aaea039e8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.179");
    }
    if current_version == "1.4-storyforge.179" {
        if previous_version == "1.4-storyforge.178" {
            return envelope.ruleset_fingerprint
                == "ea1b55609caa8f6f7ccbf251b995486f59f1971d2dc3134e98b49822ccd2a27b"
                && envelope.content_fingerprint
                    == "a61cc6691b8431f04946334cd96cc3d1918d9c06065282ae337627ffa9be537a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.178");
    }
    if current_version == "1.4-storyforge.178" {
        if previous_version == "1.4-storyforge.177" {
            return envelope.ruleset_fingerprint
                == "9f8d9c8990e4a07b90f4a187d599594ae19068afc0b8cc1f77ac7810e43066c4"
                && envelope.content_fingerprint
                    == "cd29166274a0ebe57dbf76fc40ee4807acdd51f1aee8205a7029729bb3ca53f6";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.177");
    }
    if current_version == "1.4-storyforge.177" {
        if previous_version == "1.4-storyforge.176" {
            return envelope.ruleset_fingerprint
                == "c6e53c7f87cd834bc36b2958da91cd6a4a52bc6506110e48dcb547d7afe43798"
                && envelope.content_fingerprint
                    == "ac7f3fe5a4697b06821f7d8e1c5549ec91be6a6b9526110b8a501bb9d9d98eee";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.176");
    }
    if current_version == "1.4-storyforge.176" {
        if previous_version == "1.4-storyforge.175" {
            return envelope.ruleset_fingerprint
                == "c95ec0a6d9aaf65cad415fbbf409d11a41ccbdac8b0ed3775baf0492eb4ade08"
                && envelope.content_fingerprint
                    == "01ef83ea5540f89fc70bc6c482777a1f67a996f3f771d0ebc5d81965b88bc931";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.175");
    }
    if current_version == "1.4-storyforge.175" {
        if previous_version == "1.4-storyforge.174" {
            return envelope.ruleset_fingerprint
                == "eba44e5a33166580a838cfce41e29fa1c854afbeb55becc36cc17f4fbc059c8d"
                && envelope.content_fingerprint
                    == "6e290912f422b710ce287b9fc3a92d17cdfdf916775792945c620d528f3d0a36";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.174");
    }
    if current_version == "1.4-storyforge.174" {
        if previous_version == "1.4-storyforge.173" {
            return envelope.ruleset_fingerprint
                == "3b9159c2893470bdae56bf09ac317b33182e55c6c9a0ce000dfd6c45d2a7b63a"
                && envelope.content_fingerprint
                    == "6629d4562a47604d41bfcd132616f74301fc5c5fd04e828bb2c68601713a5efa";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.173");
    }
    if current_version == "1.4-storyforge.173" {
        if previous_version == "1.4-storyforge.172" {
            return envelope.ruleset_fingerprint
                == "12c5bf5cd2725b4b76252d38c508c2f61fef37db5fa424b5c77890c9ea0a5047"
                && envelope.content_fingerprint
                    == "96605017f17697beaa978327ab382e3c7b6e5bddf679df5620648ce3d6ae40cf";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.172");
    }
    if current_version == "1.4-storyforge.172" {
        if previous_version == "1.4-storyforge.171" {
            return envelope.ruleset_fingerprint
                == "a9fce4d596d3e02d96b70c2caa742a299c4b3e205edb1de2b3210b6a81ce30d9"
                && envelope.content_fingerprint
                    == "3efa20f5b2c62615647cdbc3285d136392f848fe5d1ec77b7693efbdcae2993c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.171");
    }
    if current_version == "1.4-storyforge.171" {
        if previous_version == "1.4-storyforge.170" {
            return envelope.ruleset_fingerprint
                == "1d175d5406ff50ff2e039c8075884bfff1115e801a5d7c4a2eaebb50e833571e"
                && envelope.content_fingerprint
                    == "5ac571a9baee6d7830bb0be959740446c30b5ef73cd82be7a4dc576df4425033";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.170");
    }
    if current_version == "1.4-storyforge.170" {
        if previous_version == "1.4-storyforge.169" {
            return envelope.ruleset_fingerprint
                == "6637e1f9fa2f5a4ec6dc327b85588ff7f5e2a3c3823e4e95ad6b7b3e395669d8"
                && envelope.content_fingerprint
                    == "f9bfaca028874ac727e98c0cc3275916c6a81685b1a87fd7e1b9656b61940c88";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.169");
    }
    if current_version == "1.4-storyforge.169" {
        if previous_version == "1.4-storyforge.168" {
            return envelope.ruleset_fingerprint
                == "9f322cf3009957d92c8811af476abbb03966d27bc93096239e85192cd7272923"
                && envelope.content_fingerprint
                    == "592f9822b3f16c61fed6505c6c5e3ae7c6f0e497ceb1ba71c9f613679f744f74";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.168");
    }
    if current_version == "1.4-storyforge.168" {
        if previous_version == "1.4-storyforge.167" {
            return envelope.ruleset_fingerprint
                == "7905b8ce36559f0b414b19cada00cfe5d025cf35b881604cd0bf1c64e0bde9b2"
                && envelope.content_fingerprint
                    == "3cd33a01689ada4c5cb6c0d7ed25e518e09c423ccaf125de11d7edc61dfd0643";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.167");
    }
    if current_version == "1.4-storyforge.167" {
        if previous_version == "1.4-storyforge.166" {
            return envelope.ruleset_fingerprint
                == "58f963e108d6f5d7587b7532cd7961ef379504899640248ee4e6f86914b6f306"
                && envelope.content_fingerprint
                    == "aff1d913a73e6793b5795c988530d6062cadc0f99dd4529659b425b9e3930f40";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.166");
    }
    if current_version == "1.4-storyforge.166" {
        if previous_version == "1.4-storyforge.165" {
            return envelope.ruleset_fingerprint
                == "728cf22a949e702a7165bfb5cf147ce0281ae02a4bb8691e52b371acf02e421d"
                && envelope.content_fingerprint
                    == "62f5e31a0dce229c977c61bdf41105c2ec3fd889f80a55f8900eeaaf9ba41e3a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.165");
    }
    if current_version == "1.4-storyforge.165" {
        if previous_version == "1.4-storyforge.164" {
            return envelope.ruleset_fingerprint
                == "96ce4d87d42adf91b56b5dd9e4da0eb38d7cb4cfaf7ba27b2ade278e1c62f92e"
                && envelope.content_fingerprint
                    == "327c15a58b6f5a9d50ea4327a3f2affb1247c0a03402f79566877d30fdb6c408";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.164");
    }
    false
}
