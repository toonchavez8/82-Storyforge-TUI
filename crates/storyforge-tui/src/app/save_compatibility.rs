//! Checks published ruleset and campaign identities before loading saves.

use super::{
    SaveCompatibility, SaveEnvelope,
    save_fingerprints::{SRD_2024_WIZARD_CAMPAIGN, SRD_2024_WIZARD_PREVIOUS_CAMPAIGN},
};

/// Accept only the exact 0.1.12 wizard save when the paired-echo campaign is loaded.
pub(super) fn is_compatible_srd_2024_wizard_campaign_release(
    envelope: &SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    let SaveCompatibility {
        campaign_id,
        content_fingerprint,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        ..
    } = compatibility;
    campaign_id == "srd-2024-wizard"
        && envelope.campaign_id == campaign_id
        && envelope.campaign_version == "0.1.12"
        && envelope.content_fingerprint == SRD_2024_WIZARD_PREVIOUS_CAMPAIGN
        && ruleset_id == "storyforge.dnd5e-2024-srd"
        && envelope.ruleset_version == "0.1.43"
        && envelope.ruleset_fingerprint
            == "094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4"
        && envelope.ruleset_id == ruleset_id
        && ruleset_version == "0.1.44"
        && ruleset_fingerprint == "f6299f91878ec8950f756cb1475bd43efe8f3a95db112eaeeddd159297d353bb"
        && content_fingerprint == SRD_2024_WIZARD_CAMPAIGN
}

#[expect(
    clippy::too_many_lines,
    reason = "the ordered ruleset patch pairs stay together for save-compatibility review"
)]
pub(super) fn is_compatible_wands_wizards_patch(
    campaign_id: &str,
    ruleset_id: &str,
    previous_version: &str,
    current_version: &str,
) -> bool {
    ruleset_id == "storyforge.wands-wizards"
        && (matches!(
            (previous_version, current_version),
            ("1.4-storyforge.14", "1.4-storyforge.15")
                | ("1.4-storyforge.15", "1.4-storyforge.16")
                | ("1.4-storyforge.17", "1.4-storyforge.18")
                | ("1.4-storyforge.18", "1.4-storyforge.19")
                | ("1.4-storyforge.19", "1.4-storyforge.20")
                | ("1.4-storyforge.20", "1.4-storyforge.21")
                | ("1.4-storyforge.21", "1.4-storyforge.22")
                | ("1.4-storyforge.22", "1.4-storyforge.23")
                | ("1.4-storyforge.23", "1.4-storyforge.24")
                | ("1.4-storyforge.24", "1.4-storyforge.25")
                | ("1.4-storyforge.25", "1.4-storyforge.26")
                | ("1.4-storyforge.26", "1.4-storyforge.27")
                | ("1.4-storyforge.27", "1.4-storyforge.28")
                | ("1.4-storyforge.28", "1.4-storyforge.29")
                | ("1.4-storyforge.29", "1.4-storyforge.30")
                | ("1.4-storyforge.30", "1.4-storyforge.31")
                | ("1.4-storyforge.31", "1.4-storyforge.32")
                | ("1.4-storyforge.32", "1.4-storyforge.33")
                | ("1.4-storyforge.33", "1.4-storyforge.34")
                | ("1.4-storyforge.34", "1.4-storyforge.35")
                | ("1.4-storyforge.35", "1.4-storyforge.36")
                | ("1.4-storyforge.36", "1.4-storyforge.37")
                | ("1.4-storyforge.37", "1.4-storyforge.38")
                | ("1.4-storyforge.38", "1.4-storyforge.39")
                | ("1.4-storyforge.39", "1.4-storyforge.40")
                | ("1.4-storyforge.40", "1.4-storyforge.41")
                | ("1.4-storyforge.41", "1.4-storyforge.42")
                | ("1.4-storyforge.42", "1.4-storyforge.43")
                | ("1.4-storyforge.43", "1.4-storyforge.44")
                | ("1.4-storyforge.44", "1.4-storyforge.45")
                | ("1.4-storyforge.45", "1.4-storyforge.46")
                | ("1.4-storyforge.46", "1.4-storyforge.47")
                | ("1.4-storyforge.47", "1.4-storyforge.48")
                | ("1.4-storyforge.48", "1.4-storyforge.49")
                | ("1.4-storyforge.49", "1.4-storyforge.50")
                | ("1.4-storyforge.50", "1.4-storyforge.51")
                | ("1.4-storyforge.51", "1.4-storyforge.52")
                | ("1.4-storyforge.52", "1.4-storyforge.53")
                | ("1.4-storyforge.53", "1.4-storyforge.54")
                | ("1.4-storyforge.54", "1.4-storyforge.55")
                | ("1.4-storyforge.55", "1.4-storyforge.56")
                | ("1.4-storyforge.56", "1.4-storyforge.57")
                | ("1.4-storyforge.57", "1.4-storyforge.58")
                | ("1.4-storyforge.58", "1.4-storyforge.59")
                | ("1.4-storyforge.59", "1.4-storyforge.60")
                | ("1.4-storyforge.60", "1.4-storyforge.61")
                | ("1.4-storyforge.61", "1.4-storyforge.62")
                | ("1.4-storyforge.62", "1.4-storyforge.63")
                | ("1.4-storyforge.63", "1.4-storyforge.64")
                | ("1.4-storyforge.64", "1.4-storyforge.65")
                | ("1.4-storyforge.65", "1.4-storyforge.66")
                | ("1.4-storyforge.66", "1.4-storyforge.67")
                | ("1.4-storyforge.67", "1.4-storyforge.68")
        ) || (campaign_id != "academy-demo"
            && matches!(
                (previous_version, current_version),
                ("1.4-storyforge.68", "1.4-storyforge.69")
                    | ("1.4-storyforge.69", "1.4-storyforge.70")
                    | ("1.4-storyforge.70", "1.4-storyforge.71")
                    | ("1.4-storyforge.71", "1.4-storyforge.72")
                    | ("1.4-storyforge.72", "1.4-storyforge.73")
                    | ("1.4-storyforge.73", "1.4-storyforge.74")
                    | ("1.4-storyforge.74", "1.4-storyforge.75")
                    | ("1.4-storyforge.75", "1.4-storyforge.76")
                    | ("1.4-storyforge.76", "1.4-storyforge.77")
                    | ("1.4-storyforge.77", "1.4-storyforge.78")
                    | ("1.4-storyforge.78", "1.4-storyforge.79")
                    | ("1.4-storyforge.79", "1.4-storyforge.80")
                    | ("1.4-storyforge.80", "1.4-storyforge.81")
                    | ("1.4-storyforge.81", "1.4-storyforge.82")
                    | ("1.4-storyforge.82", "1.4-storyforge.83")
                    | ("1.4-storyforge.83", "1.4-storyforge.84")
                    | ("1.4-storyforge.84", "1.4-storyforge.85")
                    | ("1.4-storyforge.85", "1.4-storyforge.86")
                    | ("1.4-storyforge.86", "1.4-storyforge.87")
                    | ("1.4-storyforge.87", "1.4-storyforge.88")
                    | ("1.4-storyforge.88", "1.4-storyforge.89")
                    | ("1.4-storyforge.89", "1.4-storyforge.90")
                    | ("1.4-storyforge.90", "1.4-storyforge.91")
                    | ("1.4-storyforge.91", "1.4-storyforge.92")
                    | ("1.4-storyforge.92", "1.4-storyforge.93")
                    | ("1.4-storyforge.93", "1.4-storyforge.94")
                    | ("1.4-storyforge.94", "1.4-storyforge.95")
                    | ("1.4-storyforge.95", "1.4-storyforge.96")
                    | ("1.4-storyforge.96", "1.4-storyforge.97")
                    | ("1.4-storyforge.100", "1.4-storyforge.101")
                    | ("1.4-storyforge.101", "1.4-storyforge.102")
                    | ("1.4-storyforge.102", "1.4-storyforge.103")
                    | ("1.4-storyforge.103", "1.4-storyforge.104")
                    | ("1.4-storyforge.104", "1.4-storyforge.105")
                    | ("1.4-storyforge.105", "1.4-storyforge.106")
                    | ("1.4-storyforge.106", "1.4-storyforge.107")
                    | ("1.4-storyforge.107", "1.4-storyforge.108")
                    | ("1.4-storyforge.108", "1.4-storyforge.109")
                    | ("1.4-storyforge.109", "1.4-storyforge.110")
                    | ("1.4-storyforge.110", "1.4-storyforge.111")
                    | ("1.4-storyforge.111", "1.4-storyforge.112")
                    | ("1.4-storyforge.112", "1.4-storyforge.113")
                    | ("1.4-storyforge.113", "1.4-storyforge.114")
                    | ("1.4-storyforge.114", "1.4-storyforge.115")
                    | ("1.4-storyforge.115", "1.4-storyforge.116")
                    | ("1.4-storyforge.116", "1.4-storyforge.117")
                    | ("1.4-storyforge.117", "1.4-storyforge.118")
                    | ("1.4-storyforge.118", "1.4-storyforge.119")
                    | ("1.4-storyforge.119", "1.4-storyforge.120")
                    | ("1.4-storyforge.120", "1.4-storyforge.121")
                    | ("1.4-storyforge.121", "1.4-storyforge.122")
                | ("1.4-storyforge.122", "1.4-storyforge.123")
                    | ("1.4-storyforge.123", "1.4-storyforge.124")
                    | ("1.4-storyforge.124", "1.4-storyforge.125")
                    | ("1.4-storyforge.125", "1.4-storyforge.126")
                    | ("1.4-storyforge.126", "1.4-storyforge.127")
                    | ("1.4-storyforge.127", "1.4-storyforge.128")
                    | ("1.4-storyforge.128", "1.4-storyforge.129")
                    | ("1.4-storyforge.129", "1.4-storyforge.130")
                    | ("1.4-storyforge.130", "1.4-storyforge.131")
                    | ("1.4-storyforge.131", "1.4-storyforge.132")
                    | ("1.4-storyforge.132", "1.4-storyforge.133")
                    | ("1.4-storyforge.133", "1.4-storyforge.134")
                    | ("1.4-storyforge.134", "1.4-storyforge.135")
                    | ("1.4-storyforge.135", "1.4-storyforge.136")
                    | ("1.4-storyforge.136", "1.4-storyforge.137")
                    | ("1.4-storyforge.137", "1.4-storyforge.138")
                    | ("1.4-storyforge.138", "1.4-storyforge.139")
                    | ("1.4-storyforge.139", "1.4-storyforge.140")
                    | ("1.4-storyforge.140", "1.4-storyforge.141")
                    | ("1.4-storyforge.141", "1.4-storyforge.142")
                    | ("1.4-storyforge.142", "1.4-storyforge.143")
                    | ("1.4-storyforge.143", "1.4-storyforge.144")
                    | ("1.4-storyforge.144", "1.4-storyforge.145")
                    | ("1.4-storyforge.145", "1.4-storyforge.146")
                    | ("1.4-storyforge.146", "1.4-storyforge.147")
                | ("1.4-storyforge.147", "1.4-storyforge.148")
                    | ("1.4-storyforge.148", "1.4-storyforge.149")
                    | ("1.4-storyforge.149", "1.4-storyforge.150")
                    | ("1.4-storyforge.150", "1.4-storyforge.151")
                    | ("1.4-storyforge.151", "1.4-storyforge.152")
                    | ("1.4-storyforge.152", "1.4-storyforge.153")
                    | ("1.4-storyforge.153", "1.4-storyforge.154")
                    | ("1.4-storyforge.154", "1.4-storyforge.155")
                    | ("1.4-storyforge.155", "1.4-storyforge.156")
                    | ("1.4-storyforge.156", "1.4-storyforge.157")
                    | ("1.4-storyforge.157", "1.4-storyforge.158")
                    | ("1.4-storyforge.158", "1.4-storyforge.159")
                    | ("1.4-storyforge.159", "1.4-storyforge.160")
                    | ("1.4-storyforge.160", "1.4-storyforge.161")
                    | ("1.4-storyforge.161", "1.4-storyforge.162")
                    | ("1.4-storyforge.162", "1.4-storyforge.163")
                    | ("1.4-storyforge.163", "1.4-storyforge.164")
                    | ("1.4-storyforge.164", "1.4-storyforge.165")
                    | ("1.4-storyforge.165", "1.4-storyforge.166")
                    | ("1.4-storyforge.166", "1.4-storyforge.167")
                    | ("1.4-storyforge.167", "1.4-storyforge.168")
                    | ("1.4-storyforge.168", "1.4-storyforge.169")
                    | ("1.4-storyforge.169", "1.4-storyforge.170")
                    | ("1.4-storyforge.170", "1.4-storyforge.171")
                    | ("1.4-storyforge.171", "1.4-storyforge.172")
                    | ("1.4-storyforge.172", "1.4-storyforge.173")
                    | ("1.4-storyforge.173", "1.4-storyforge.174")
                    | ("1.4-storyforge.174", "1.4-storyforge.175")
                    | ("1.4-storyforge.175", "1.4-storyforge.176")
                    | ("1.4-storyforge.176", "1.4-storyforge.177")
                    | ("1.4-storyforge.177", "1.4-storyforge.178")
                    | ("1.4-storyforge.178", "1.4-storyforge.179")
                    | ("1.4-storyforge.179", "1.4-storyforge.180")
                    | ("1.4-storyforge.180", "1.4-storyforge.181")
                    | ("1.4-storyforge.181", "1.4-storyforge.182")
                    | ("1.4-storyforge.182", "1.4-storyforge.183")
                    | ("1.4-storyforge.183", "1.4-storyforge.184")
                    | ("1.4-storyforge.184", "1.4-storyforge.185")
                    | ("1.4-storyforge.185", "1.4-storyforge.186")
                    | ("1.4-storyforge.186", "1.4-storyforge.187")
                    | ("1.4-storyforge.187", "1.4-storyforge.188")
                    | ("1.4-storyforge.188", "1.4-storyforge.189")
                | ("1.4-storyforge.189", "1.4-storyforge.190")
                | ("1.4-storyforge.190", "1.4-storyforge.191")
                | ("1.4-storyforge.191", "1.4-storyforge.192")
                | ("1.4-storyforge.192", "1.4-storyforge.193")
                | ("1.4-storyforge.193", "1.4-storyforge.194")
                | ("1.4-storyforge.194", "1.4-storyforge.195")
                | ("1.4-storyforge.195", "1.4-storyforge.196")
                | ("1.4-storyforge.196", "1.4-storyforge.197")
                | ("1.4-storyforge.197", "1.4-storyforge.198")
                | ("1.4-storyforge.198", "1.4-storyforge.199")
                | ("1.4-storyforge.199", "1.4-storyforge.200")
                | ("1.4-storyforge.200", "1.4-storyforge.201")
                | ("1.4-storyforge.201", "1.4-storyforge.202")
                | ("1.4-storyforge.202", "1.4-storyforge.203")
                | ("1.4-storyforge.203", "1.4-storyforge.204")
                | ("1.4-storyforge.204", "1.4-storyforge.205")
                | ("1.4-storyforge.205", "1.4-storyforge.206")
                | ("1.4-storyforge.206", "1.4-storyforge.207")
                | ("1.4-storyforge.207", "1.4-storyforge.208")
                | ("1.4-storyforge.208", "1.4-storyforge.209")
                | ("1.4-storyforge.209", "1.4-storyforge.210")
                | ("1.4-storyforge.210", "1.4-storyforge.211")
                | ("1.4-storyforge.211", "1.4-storyforge.212")
                | ("1.4-storyforge.212", "1.4-storyforge.213")
                | ("1.4-storyforge.213", "1.4-storyforge.214")
                | ("1.4-storyforge.214", "1.4-storyforge.215")
                | ("1.4-storyforge.215", "1.4-storyforge.216")
                | ("1.4-storyforge.216", "1.4-storyforge.217")
                | ("1.4-storyforge.217", "1.4-storyforge.218" | "1.4-storyforge.219" | "1.4-storyforge.220" | "1.4-storyforge.221" | "1.4-storyforge.222" | "1.4-storyforge.223" | "1.4-storyforge.224" | "1.4-storyforge.225" | "1.4-storyforge.226")
                | ("1.4-storyforge.218", "1.4-storyforge.219" | "1.4-storyforge.220" | "1.4-storyforge.221" | "1.4-storyforge.222" | "1.4-storyforge.223" | "1.4-storyforge.224" | "1.4-storyforge.225" | "1.4-storyforge.226")
                | ("1.4-storyforge.219", "1.4-storyforge.220" | "1.4-storyforge.221" | "1.4-storyforge.222" | "1.4-storyforge.223" | "1.4-storyforge.224" | "1.4-storyforge.225" | "1.4-storyforge.226")
                | ("1.4-storyforge.220", "1.4-storyforge.221" | "1.4-storyforge.222" | "1.4-storyforge.223" | "1.4-storyforge.224" | "1.4-storyforge.225" | "1.4-storyforge.226")
                | ("1.4-storyforge.221", "1.4-storyforge.222")
                | ("1.4-storyforge.222", "1.4-storyforge.223")
                | ("1.4-storyforge.223", "1.4-storyforge.224")
                | ("1.4-storyforge.224", "1.4-storyforge.225")
                | ("1.4-storyforge.225", "1.4-storyforge.226")
                | ("1.4-storyforge.226", "1.4-storyforge.227")
                | ("1.4-storyforge.227", "1.4-storyforge.228")
                | ("1.4-storyforge.228", "1.4-storyforge.229")
                | ("1.4-storyforge.229", "1.4-storyforge.230")
                | ("1.4-storyforge.230", "1.4-storyforge.231")
                | ("1.4-storyforge.231", "1.4-storyforge.232")
            ))
            // Keep saves that skipped the prior app patch readable when both
            // adjacent transitions are known to be save-compatible.
            || (campaign_id != "academy-demo"
                && previous_version == "1.4-storyforge.114"
                && matches!(
                    current_version,
                    "1.4-storyforge.116"
                        | "1.4-storyforge.117"
                        | "1.4-storyforge.118"
                        | "1.4-storyforge.119"
                        | "1.4-storyforge.120"
                        | "1.4-storyforge.121"
                        | "1.4-storyforge.122"
                        | "1.4-storyforge.123"
                        | "1.4-storyforge.124"
                        | "1.4-storyforge.125"
                        | "1.4-storyforge.126"
                        | "1.4-storyforge.127"
                        | "1.4-storyforge.128"
                        | "1.4-storyforge.129"
                        | "1.4-storyforge.130"
                        | "1.4-storyforge.131"
                        | "1.4-storyforge.132"
                        | "1.4-storyforge.133"
                        | "1.4-storyforge.134"
                        | "1.4-storyforge.135"
                        | "1.4-storyforge.136"
                        | "1.4-storyforge.137"
                        | "1.4-storyforge.138"
                        | "1.4-storyforge.139"
                        | "1.4-storyforge.140"
                        | "1.4-storyforge.141"
                        | "1.4-storyforge.142"
                        | "1.4-storyforge.143"
                        | "1.4-storyforge.144"
                        | "1.4-storyforge.145"
                        | "1.4-storyforge.146"
                        | "1.4-storyforge.147"
                        | "1.4-storyforge.148"
                        | "1.4-storyforge.149"
                        | "1.4-storyforge.150"
                        | "1.4-storyforge.151"
                        | "1.4-storyforge.152"
                        | "1.4-storyforge.153"
                        | "1.4-storyforge.154"
                        | "1.4-storyforge.155"
                        | "1.4-storyforge.156"
                        | "1.4-storyforge.157"
                        | "1.4-storyforge.158"
                        | "1.4-storyforge.159"
                        | "1.4-storyforge.160"
                        | "1.4-storyforge.161"
                        | "1.4-storyforge.162"
                        | "1.4-storyforge.163"
                        | "1.4-storyforge.164"
                        | "1.4-storyforge.165"
                        | "1.4-storyforge.166"
                        | "1.4-storyforge.167"
                        | "1.4-storyforge.168"
                        | "1.4-storyforge.169"
                | "1.4-storyforge.170"
                    | "1.4-storyforge.171"
                | "1.4-storyforge.172"
                | "1.4-storyforge.173"
                | "1.4-storyforge.174"
                | "1.4-storyforge.175"
                | "1.4-storyforge.176"
                        | "1.4-storyforge.177"
                        | "1.4-storyforge.178"
                        | "1.4-storyforge.179"
                        | "1.4-storyforge.180"
                        | "1.4-storyforge.181"
                        | "1.4-storyforge.182"
                        | "1.4-storyforge.183"
                        | "1.4-storyforge.184"
                        | "1.4-storyforge.185"
                        | "1.4-storyforge.186"
                        | "1.4-storyforge.187"
                        | "1.4-storyforge.188"
                        | "1.4-storyforge.189"
                        | "1.4-storyforge.190"
                        | "1.4-storyforge.191"
                        | "1.4-storyforge.192"
                        | "1.4-storyforge.193"
                        | "1.4-storyforge.194"
                        | "1.4-storyforge.195"
                        | "1.4-storyforge.196"
                        | "1.4-storyforge.197"
                        | "1.4-storyforge.198"
                        | "1.4-storyforge.199"
                        | "1.4-storyforge.200"
                        | "1.4-storyforge.201"
                        | "1.4-storyforge.202"
                        | "1.4-storyforge.203"
                        | "1.4-storyforge.204"
                        | "1.4-storyforge.205"
                        | "1.4-storyforge.206"
                        | "1.4-storyforge.207"
                        | "1.4-storyforge.208"
                        | "1.4-storyforge.209"
                        | "1.4-storyforge.210"
                        | "1.4-storyforge.211"
                        | "1.4-storyforge.212"
                        | "1.4-storyforge.213"
                        | "1.4-storyforge.214"
                        | "1.4-storyforge.215"
                        | "1.4-storyforge.216"
                        | "1.4-storyforge.217"
                        | "1.4-storyforge.218"
                        | "1.4-storyforge.219"
                        | "1.4-storyforge.220"
                        | "1.4-storyforge.221"
                        | "1.4-storyforge.222"
                        | "1.4-storyforge.223"
                        | "1.4-storyforge.224"
                        | "1.4-storyforge.225"
                        | "1.4-storyforge.226"
                        | "1.4-storyforge.227"
                        | "1.4-storyforge.228"
                        | "1.4-storyforge.229"
                        | "1.4-storyforge.230"
                        | "1.4-storyforge.231"
                        | "1.4-storyforge.232"
                ))
            || (campaign_id == "academy-demo"
                && matches!(
                    (previous_version, current_version),
                    ("1.4-storyforge.16", "1.4-storyforge.17")
                        | (
                            "1.4-storyforge.18" | "1.4-storyforge.19",
                            "1.4-storyforge.20"
                        )
                        | (
                            "1.4-storyforge.19" | "1.4-storyforge.20",
                            "1.4-storyforge.21"
                                | "1.4-storyforge.22"
                                | "1.4-storyforge.23"
                                | "1.4-storyforge.24"
                                | "1.4-storyforge.25"
                                | "1.4-storyforge.26"
                                | "1.4-storyforge.27"
                                | "1.4-storyforge.28"
                                | "1.4-storyforge.29"
                                | "1.4-storyforge.30"
                                | "1.4-storyforge.31"
                                | "1.4-storyforge.32"
                                | "1.4-storyforge.33"
                                | "1.4-storyforge.34"
                                | "1.4-storyforge.35"
                                | "1.4-storyforge.36"
                                | "1.4-storyforge.37"
                                | "1.4-storyforge.38"
                                | "1.4-storyforge.39"
                                | "1.4-storyforge.40"
                                | "1.4-storyforge.41"
                                | "1.4-storyforge.42"
                                | "1.4-storyforge.43"
                        )
                        | (
                            "1.4-storyforge.39",
                            "1.4-storyforge.40"
                                | "1.4-storyforge.41"
                                | "1.4-storyforge.42"
                                | "1.4-storyforge.43"
                        )
                        | (
                            "1.4-storyforge.40",
                            "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43"
                        )
                )))
}

pub(super) fn is_compatible_tactical_release(
    envelope: &SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    compatibility.campaign_id == "tactical-demo"
        && compatibility.ruleset_id == "storyforge.tactical-srd-demo"
        && envelope.ruleset_version == "0.1.0"
        && compatibility.ruleset_version == "0.1.0"
        && compatibility.ruleset_fingerprint
            == "4840c64310f9aa5f1d3c375856004096b8b301a6f2821575b7825928828d01c5"
        && compatibility.content_fingerprint
            == "0afc2d558999140b440e3584754fd2e5babd72f6646dbfe07449f0a06f9f3b49"
        && envelope.ruleset_fingerprint == compatibility.ruleset_fingerprint
        && matches!(
            envelope.content_fingerprint.as_str(),
            "5005c120e01345064d2675927e9d9f5c3a3fd271d1fff3411885942f72905025"
                | "58901252c0d21bd81227e169ba0ef3a491df6394c26ad1bbb508d3ec8a58c03c"
                | "3cf51bafba2326a1630892d1baf4f2fc26c590f6323c106889ed19af4eedaca2"
                | "e8894b9a87cfd2267cbab187ab71243f7044c089dfbbb102f21589b0fc5be7cc"
                | "3d6a6f9e5835b00689ac21024395727476fb6e65de4e05cedbcdffcacd3e1195"
                | "b7162ba592d614459fee8b11408f0e4f043040656e6c86aca936044edbcc0259"
                | "36e996d7fdff6b678ac9655035ce2dcae7d0174b555b6e0b10dcb0c5fe1522c7"
                | "e09ad6b128a2bdf91196bc9a585baef89152d5e5df6b6c42332d83155f8b5075"
        )
}

pub(super) fn is_compatible_social_release(
    envelope: &SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    compatibility.campaign_id == "social-demo"
        && compatibility.ruleset_id == "storyforge.dnd5e-2014-srd"
        && compatibility.ruleset_fingerprint
            == "40b2794eb4d71345d1d3b65eff361c912d6046783f841ccae968d9a300dfd35d"
        && envelope.ruleset_fingerprint == compatibility.ruleset_fingerprint
        && compatibility.content_fingerprint
            == "a7474b0804ec5c17e11a848d5153a3b0fda1bc7b011cd49f726f04a4101de030"
        && envelope.content_fingerprint
            == "bd94a6b965f8897a450944459e71838c79cc7e071d2f37b1a7c957fc0245ea53"
}

pub(super) fn is_compatible_observatory_release(
    envelope: &SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    compatibility.campaign_id == "shattered-observatory"
        && compatibility.ruleset_id == "storyforge.tactical-srd-demo"
        && matches!(
            (
                envelope.campaign_version.as_str(),
                envelope.content_fingerprint.as_str()
            ),
            (
                "0.1.0",
                "3098e5b588da505ca307254dd543731c3f52d12783082b95813497b51d58078a"
            ) | (
                "0.1.1",
                "05e9d0f830882160000b5ba74dd87bfb5d894515e12a71d6c360de38568c5075"
            ) | (
                "0.1.2",
                "acd35d6c2eb245e7be4c7a824a45999ebaca4057e91dfd2e5fe6a8dff6851c58"
            ) | (
                "0.1.3",
                "365aaa9146e1fe696f3868cf3e7dabbe159ee94de891147d25ff97955eb1f97b"
            )
        )
        && envelope.ruleset_version == "0.1.0"
        && compatibility.ruleset_version == "0.1.0"
        && compatibility.ruleset_fingerprint
            == "4840c64310f9aa5f1d3c375856004096b8b301a6f2821575b7825928828d01c5"
        && envelope.ruleset_fingerprint == compatibility.ruleset_fingerprint
        && compatibility.content_fingerprint
            == "a0c65aac90e2ad72e0c2259a66cfedb6610bdf82c74e7ff1a78c4fd06b9607fe"
}

pub(super) fn is_compatible_embedded_ruleset(
    envelope: &SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    let fingerprints = match compatibility.campaign_id {
        "social-demo" => (
            "11831b1441fdb89b901d5a7b73526af9f6c2fbe9fbff857e1226dd7161e7ec21",
            "a7474b0804ec5c17e11a848d5153a3b0fda1bc7b011cd49f726f04a4101de030",
        ),
        "relationship-demo" => (
            "c342c1fde9a6bf78a39e4e92535ee3ae42aa40a614ba61de38c477d93750090d",
            "9f0bc1463d7b631cd14efe68cc22768c41d307fab64245b186fd54d4361754bc",
        ),
        _ => return false,
    };
    compatibility.ruleset_id == "storyforge.dnd5e-2014-srd"
        && compatibility.ruleset_fingerprint
            == "40b2794eb4d71345d1d3b65eff361c912d6046783f841ccae968d9a300dfd35d"
        && envelope.ruleset_fingerprint == compatibility.ruleset_fingerprint
        && envelope.ruleset_version == compatibility.ruleset_version
        && envelope.content_fingerprint == fingerprints.0
        && compatibility.content_fingerprint == fingerprints.1
}
