//! Compatibility pairs for the earliest published Academy saves.

use super::SaveEnvelope;

#[expect(
    clippy::too_many_lines,
    reason = "published fingerprint pairs are kept together for auditability"
)]
pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    match (previous_version, current_version) {
        (
            "1.4-storyforge.21",
            "1.4-storyforge.22" | "1.4-storyforge.23" | "1.4-storyforge.24" | "1.4-storyforge.25"
            | "1.4-storyforge.26" | "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29"
            | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33"
            | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "711873861d2668a9011f9b6ae6476044ba693fc64c97e9bf4e3da631e371166f"
                && envelope.content_fingerprint
                    == "7ec8b23f62cfe7fe0f942913887334f7b406a7dc69651d1b88f9ac164513e3a4"
        }
        (
            "1.4-storyforge.22",
            "1.4-storyforge.23" | "1.4-storyforge.24" | "1.4-storyforge.25" | "1.4-storyforge.26"
            | "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30"
            | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34"
            | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "fe60217dd1a0d900012f1503451a452229d6dd8c20cbdbd9c8d2a3a4b5fd1183"
                && envelope.content_fingerprint
                    == "e56f939b29163d43cc508922f847c078f8fb80c080c0838ae874192b44dcb3d0"
        }
        (
            "1.4-storyforge.23",
            "1.4-storyforge.24" | "1.4-storyforge.25" | "1.4-storyforge.26" | "1.4-storyforge.27"
            | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31"
            | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35"
            | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "69d4998751cc065818dc85ca8721c3b6b7d9df1ae4b517890ea7e3865688a504"
                && envelope.content_fingerprint
                    == "42cd7f56e88a5e3f34972fd07fffbc687e7f941671884dbcdbeadc081f5103da"
        }
        (
            "1.4-storyforge.24",
            "1.4-storyforge.25" | "1.4-storyforge.26" | "1.4-storyforge.27" | "1.4-storyforge.28"
            | "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32"
            | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36"
            | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "14117403a007541dc5323e81f2f9213f1b9e2c32a5ea8f3b3518c9832ec7687b"
                && envelope.content_fingerprint
                    == "f2c7554e6762a2ba54cbd9af0d60469148555b5d5c648b77f512e7fc49b9668b"
        }
        (
            "1.4-storyforge.25",
            "1.4-storyforge.26" | "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29"
            | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33"
            | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "13f72fb055bdf02e97bf17efc666782c6e4cd325d64ea10d2f3b305a5fc0b8e4"
                && envelope.content_fingerprint
                    == "4ef3674a1b6d295f868b5737f6980585214cc685be214b7de42feff02285a435"
        }
        (
            "1.4-storyforge.26",
            "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30"
            | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34"
            | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "c2e72ab95fab387cabee7ac1aee75db2a488386233a6873c67a005a249f37f86"
                && envelope.content_fingerprint
                    == "cfd66ad39f8aedfd99b6bca8ade1e32641ac3c1d01e57cd10ca1114144b8ba91"
        }
        (
            "1.4-storyforge.27",
            "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31"
            | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35"
            | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "9d540aa00afcba65a61b0af0ab48c7885279cf0be099716e3c45d1967f8128a7"
                && envelope.content_fingerprint
                    == "75c49a3c4517719a023009c19e7b8c9285ac4446aa94f1d164ca6815fce5374c"
        }
        (
            "1.4-storyforge.28",
            "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32"
            | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36"
            | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "4903c07b3dc49bb38abc1152e094a7e99efd7f46b5dfd98ab948c4497e3b9732"
                && envelope.content_fingerprint
                    == "0829fb68182d2e4f3e687b62bb61c8241c6232f92a5c331635b650ceb7f633a0"
        }
        (
            "1.4-storyforge.29",
            "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33"
            | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "8fe60c913d5e6eb5ba06f73d05ac916989a5a56f077baed3bfc30301fe8fb871"
                && envelope.content_fingerprint
                    == "9abad1c283c74acd6b235f1a9de5d1e5b8457a24159ac292a768c18689af0b10"
        }
        (
            "1.4-storyforge.30",
            "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34"
            | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "81748828f3838d9e59419915dccc20c6bfba2d479dfebbbfcd873aacdc05346e"
                && envelope.content_fingerprint
                    == "0b2ba797bc84bd930708d4b1fc0b396fc0e54077a35c202347ea46967b4160bb"
        }
        (
            "1.4-storyforge.31",
            "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35"
            | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "1354712a15e4975769e48db025e2283328cd70443d087d280283081cdcbb38e9"
                && envelope.content_fingerprint
                    == "8d20c7e6ee0d0ae74d6a9ae810f51530fac1b140fbbcbcca08e46146c9725cb1"
        }
        (
            "1.4-storyforge.32",
            "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36"
            | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "ff50808dec20469facad01dd33723ee3bf93f0b7b5ebf50030f623c510cb75de"
                && envelope.content_fingerprint
                    == "b341622698b0914b13f8dad4be906d79814ada61647cd19d1d7bd7a416691f85"
        }
        (
            "1.4-storyforge.33",
            "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "52efbb421bb194125af836e49a46b47f4bf4665fabd3d4c0d2fdbbd1adb0f88d"
                && envelope.content_fingerprint
                    == "6711243af12d30794dc7b769b8b1b371bec95da18f3781facc5d9679db88e15e"
        }
        (
            "1.4-storyforge.34",
            "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        )
        | (
            "1.4-storyforge.35",
            "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "d9700e3f6711a90c0ec250307fcee1f3c0501f32f18726d003f8067d4e3b2ab7"
                && envelope.content_fingerprint
                    == "00b39500c4aa77c71cd174a372ebf4ce2c77467e606b7dad4b33bb6b899f2506"
        }
        (
            "1.4-storyforge.36",
            "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "f1ebf871b1b91995a8c23f2bb411096ccca880c38546406307d3390af5fe61e3"
                && envelope.content_fingerprint
                    == "23d4132b04aa7bd3ee05362dc7e9dc85b3b68ec1f59d0cc84ff2e7e36eec3a3a"
        }
        (
            "1.4-storyforge.37",
            "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "bfac48c6404793a289e8d6bdd3c4c46d3c8874a6c7db4af72313e84aba538b52"
                && envelope.content_fingerprint
                    == "093977f7935da559638ca8c7835563216d74303937d546f946fa1684b7dd1d8d"
        }
        (
            "1.4-storyforge.38",
            "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "d68706f97e15dea27a5d5e08fc3b204a27a1cec64b736e55ebf32cb903399f7a"
                && envelope.content_fingerprint
                    == "d5746881903beadb801b639007e791fff0b5caba2daa42c6a5c0f35c38d3e68c"
        }
        (
            "1.4-storyforge.39",
            "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "c080cbfe4418f366276516928632971c6fc46aaa37c79c8f71db21010ea48ac2"
                && envelope.content_fingerprint
                    == "b27778eb9b12856fb14d3f22450577da8f2bc16535d587c476a3c2e582b4bf8c"
        }
        ("1.4-storyforge.40", "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43") => {
            envelope.ruleset_fingerprint
                == "f9f71e16fc547656b316a8f7f5b9de57cf569f95da5c301c3596693458fc2fd3"
                && envelope.content_fingerprint
                    == "f34af9ecfcc97df442f662f947e5895af0b4befb7d2d90cb339cc6480f4239e6"
        }
        ("1.4-storyforge.41", "1.4-storyforge.42" | "1.4-storyforge.43") => {
            envelope.ruleset_fingerprint
                == "0012299836291da88a318c01732d2f0303d72c92bbd6d0591024c2415aa5fdf8"
                && envelope.content_fingerprint
                    == "c897d4f828e051d4f442b50adf28244df8e4e73e9df0694f1c42423f6561e240"
        }
        ("1.4-storyforge.42", "1.4-storyforge.43") => {
            envelope.ruleset_fingerprint
                == "0bb4ecb203e172e5e46ea3fc306b2a628c9ca92bbd49c4393315c891214610d0"
                && envelope.content_fingerprint
                    == "4309794f36438c7ada0b4c54612e52a7edecfa6146eb622430fce3aeec365b84"
        }
        _ => false,
    }
}
