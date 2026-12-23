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
    if current_version == "1.4-storyforge.164" {
        if previous_version == "1.4-storyforge.163" {
            return envelope.ruleset_fingerprint
                == "542cc2dd2243a8cab369608624a3ad9433456a35a8d9d9cf968dda78fbb981ee"
                && envelope.content_fingerprint
                    == "bca2ee17b5b1af30b1aa6b0355a1b5b7375e35db429c1d99860e77ce819b9617";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.163");
    }
    if current_version == "1.4-storyforge.163" {
        if previous_version == "1.4-storyforge.162" {
            return envelope.ruleset_fingerprint
                == "43d97028c730ec9fd82b0b0dfcfc90547ba79d927b54a38ecae974e370010a15"
                && envelope.content_fingerprint
                    == "77172e908414255a90f9c2cb8c54c4a989c4f2716d07188c013ea667c1422c83";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.162");
    }
    if current_version == "1.4-storyforge.162" {
        if previous_version == "1.4-storyforge.161" {
            return envelope.ruleset_fingerprint
                == "882515e14b36981995f0682a7618bc6090b62ce9cf316c96ddaea4fe5bebb8bd"
                && envelope.content_fingerprint
                    == "9d301873a58e19291069fc52b2eb30e33bbab0d2ee38644657ece8f9c58c9a04";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.161");
    }
    if current_version == "1.4-storyforge.161" {
        if previous_version == "1.4-storyforge.160" {
            return envelope.ruleset_fingerprint
                == "76813e4aafccb086676ef31fa9a63b1aa44cf1cf4c9e9eeb8fa4d45e78f4e6a0"
                && envelope.content_fingerprint
                    == "ebefbdbd1e300be5e70db1de99a22f9fc625eb2ff492dfcf6e7f6f15059421f2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.160");
    }
    if current_version == "1.4-storyforge.160" {
        if previous_version == "1.4-storyforge.159" {
            return envelope.ruleset_fingerprint
                == "c40f773622d52b33e3c2a4798cd152e2cb1dfa2a25df73fc8d5422cef693442c"
                && envelope.content_fingerprint
                    == "e5c4de4828553d5cf92826d085cad89f1925ad0a50162cb3ba6a9ece5c44b884";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.159");
    }
    if current_version == "1.4-storyforge.159" {
        if previous_version == "1.4-storyforge.158" {
            return envelope.ruleset_fingerprint
                == "718d3aee2a6583c1c173f33174d8dc8342febec7853f2db91be5304d3a3d40f5"
                && envelope.content_fingerprint
                    == "0fe4fb985c1fab4307b6b090334a9f031c1d26cc51403d353cf672a1b3798321";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.158");
    }
    if current_version == "1.4-storyforge.158" {
        if previous_version == "1.4-storyforge.157" {
            return envelope.ruleset_fingerprint
                == "98634fd1d36bb1b2c82e1c30a5880945fdff553315fcae0d2381991d2032cfc9"
                && envelope.content_fingerprint
                    == "296bfb3f5e656678c1dbbd77027d593b61aa30c70196115663811163584d7256";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.157");
    }
    if current_version == "1.4-storyforge.157" {
        if previous_version == "1.4-storyforge.156" {
            return envelope.ruleset_fingerprint
                == "56107d2378ff89e5c9bcc7210df47320153f1166cf514bc10cfd1285dc7543a3"
                && envelope.content_fingerprint
                    == "dea73f7f311748283adf6695d840f23fd531900d09127757b2c3dda421a87820";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.156");
    }
    if current_version == "1.4-storyforge.156" {
        if previous_version == "1.4-storyforge.155" {
            return envelope.ruleset_fingerprint
                == "5bdb01bc275bb396c77d8d1fee2d69b156d0eb79c0f30283b13f3d2d9cd14077"
                && envelope.content_fingerprint
                    == "dcc41c948f387b87be99e857ae0fac6c6e35370d513d6ca24b55d72e3f87bde7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.155");
    }
    if current_version == "1.4-storyforge.155" {
        if previous_version == "1.4-storyforge.154" {
            return envelope.ruleset_fingerprint
                == "9eb3e71f2c9480b637ec1b295c133bef1ea548a4947d22b48faf2c8183d0c478"
                && envelope.content_fingerprint
                    == "e2d01ee1261f2a4412efe2da6764d07acc6b18bca8b1a1171720120b7cdfa144";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.154");
    }
    if current_version == "1.4-storyforge.154" {
        if previous_version == "1.4-storyforge.153" {
            return envelope.ruleset_fingerprint
                == "308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f"
                && envelope.content_fingerprint
                    == "ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.153");
    }
    if current_version == "1.4-storyforge.153" {
        if previous_version == "1.4-storyforge.152" {
            return envelope.ruleset_fingerprint
                == "413fb7b7c88852a0e62fe3ee703487ccfcc12f01a8fb413651743183bcdd93c0"
                && envelope.content_fingerprint
                    == "0838e8730823c50c1d84dc9fa4d72d7b6edbd80132ac750baaa4a1f6554e661e";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.152");
    }
    if current_version == "1.4-storyforge.152" {
        if previous_version == "1.4-storyforge.151" {
            return envelope.ruleset_fingerprint
                == "069a1ed6b8a061dd91b53b6704ebd0575bc13c9aab6b205963d35e67aee4bcf8"
                && envelope.content_fingerprint
                    == "876b465fedcd6fed734218031251a57099d23861fcdb72bf0ffcce83efb89e65";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.151");
    }
    if current_version == "1.4-storyforge.151" {
        if previous_version == "1.4-storyforge.150" {
            return envelope.ruleset_fingerprint
                == "39db422caa056fdeadd15431212c18dd9a089d51f5fa3edf35e3c45e3c5555e8"
                && envelope.content_fingerprint
                    == "8a82ecec3d60b53d21d9877997929fc7375f7f57f1823cb6bb1fec3a0abb062b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.150");
    }
    if current_version == "1.4-storyforge.150" {
        if previous_version == "1.4-storyforge.149" {
            return envelope.ruleset_fingerprint
                == "b87c850099bd1556952f31ba0054c7e24266e34da048551a94e5a4c0e89180df"
                && envelope.content_fingerprint
                    == "27dca8986b5a0aebf29976df9e43a626d860d97b8aa4fc5982ed02e29d4f895a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.149");
    }
    if current_version == "1.4-storyforge.149" {
        if previous_version == "1.4-storyforge.148" {
            return envelope.ruleset_fingerprint
                == "4a5c5271b3e788a08eed538267aa0ff67199fa959c165c1a816084af4a41a1c3"
                && envelope.content_fingerprint
                    == "6d638ad1de8f299ee4cdc6b9ff4845e164c1cb4423791c1403a2d93656060627";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.148");
    }
    if current_version == "1.4-storyforge.148" {
        if previous_version == "1.4-storyforge.147" {
            return envelope.ruleset_fingerprint
                == "f7b5c30b7a0abdaf9c00e88decd5cd4427eee499ac86bba9b482bc2344b9ad42"
                && envelope.content_fingerprint
                    == "d065671c152f705b003750561a1980f06f3b2ec7da21c639ca7e76f6a9dfe679";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.147");
    }
    if current_version == "1.4-storyforge.147" {
        if previous_version == "1.4-storyforge.146" {
            return envelope.ruleset_fingerprint
                == "71cc0e3dbbc31fc754c6b04c6a958c3fd9a22224544429a6dd16f83de6dfe4d1"
                && envelope.content_fingerprint
                    == "5fd57fc12b5117b0bda663619efe1b642237a593f4464027bb5e3cc0a3f73067";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.146");
    }
    if current_version == "1.4-storyforge.146" {
        if previous_version == "1.4-storyforge.145" {
            return envelope.ruleset_fingerprint
                == "3e2c7c6d2d485e90e1cca8470b26d8084fb5f27deceeaa95d844cb667f2dc3e6"
                && envelope.content_fingerprint
                    == "3c2f2df2383d1bd4eb5f2dd1013bb89038244aa03e38a07035bcdd12a1c07e36";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.145");
    }
    if current_version == "1.4-storyforge.145" {
        if previous_version == "1.4-storyforge.144" {
            return envelope.ruleset_fingerprint
                == "208b68162bde88d313a9d866680f2d0ffadc05949c1dd4cdd596490362ed40ed"
                && envelope.content_fingerprint
                    == "7e9c1bdc390ea610b391c5f012bc722b1e2997d094c6dc0e877309a66e3c8962";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.144");
    }
    if current_version == "1.4-storyforge.144" {
        if previous_version == "1.4-storyforge.143" {
            return envelope.ruleset_fingerprint
                == "6b1652dc03cf637e05401892747d098d62d1f7ab5d70eb61b868e651a5e07385"
                && envelope.content_fingerprint
                    == "991fc62cdd83703c102e878f8ab48fcf164782c6ca04e2712205ca0b83c2ae41";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.143");
    }
    if current_version == "1.4-storyforge.143" {
        if previous_version == "1.4-storyforge.142" {
            return envelope.ruleset_fingerprint
                == "a41172ae1c881b941eedfabb6c325e7cf6c3e0a7ecaa1befef86272c1a8ee9b2"
                && envelope.content_fingerprint
                    == "5713027c9e1d2b47f209d45418df9f5f5c813f82c102208f84013edac26a92ec";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.142");
    }
    if current_version == "1.4-storyforge.142" {
        if previous_version == "1.4-storyforge.141" {
            return envelope.ruleset_fingerprint
                == "65da299d465f084788da90845a7c74bb20329195d63e34bcf8c9cfe5fc3960ac"
                && envelope.content_fingerprint
                    == "29ff490f5136b69c7a780f420c5f26f70ef8bf5428f85db3d098d9d2b797e92a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.141");
    }
    if current_version == "1.4-storyforge.141" {
        if previous_version == "1.4-storyforge.140" {
            return envelope.ruleset_fingerprint
                == "4622518e2be46262be4ddf6bc96fde0f8f1b9815f18b1912a06d58070f0d5764"
                && envelope.content_fingerprint
                    == "59f7d24dca43c4454d210a245425b25278bae2c83c5326ddfba62e71ffe17b4f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.140");
    }
    false
}
