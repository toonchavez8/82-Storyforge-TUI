//! Published fingerprints protect migrations from accepting unrelated saves.

use super::SaveEnvelope;

mod historical;
mod releases_118_140;
mod releases_141_164;
mod releases_165_188;
mod releases_189_212;
mod releases_213_241;
mod releases_242;
mod releases_243;
mod releases_244;
mod releases_245;
mod releases_246;
mod releases_247;
mod releases_44_45;
mod releases_46_69;
mod releases_70_93;
mod releases_94_117;
mod srd;

#[cfg(test)]
pub(super) use srd::SRD_2024;
pub(super) use srd::{
    SRD_2014_WIZARD_CAMPAIGN, SRD_2024_FIGHTER_CAMPAIGN, SRD_2024_WIZARD_CAMPAIGN,
    SRD_2024_WIZARD_PREVIOUS_CAMPAIGN, previous_srd_campaign_fingerprint,
    previous_srd_fingerprints,
};

pub(super) fn is_compatible_academy_release(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    match current_version {
        "1.4-storyforge.247" => releases_247::matches(envelope, previous_version, current_version),
        "1.4-storyforge.246" => releases_246::matches(envelope, previous_version, current_version),
        "1.4-storyforge.245" => releases_245::matches(envelope, previous_version, current_version),
        "1.4-storyforge.244" => releases_244::matches(envelope, previous_version, current_version),
        "1.4-storyforge.243" => releases_243::matches(envelope, previous_version, current_version),
        "1.4-storyforge.242" => releases_242::matches(envelope, previous_version, current_version),
        "1.4-storyforge.241" | "1.4-storyforge.240" | "1.4-storyforge.239"
        | "1.4-storyforge.238" | "1.4-storyforge.237" | "1.4-storyforge.236"
        | "1.4-storyforge.235" | "1.4-storyforge.234" | "1.4-storyforge.233"
        | "1.4-storyforge.232" | "1.4-storyforge.231" | "1.4-storyforge.230"
        | "1.4-storyforge.229" | "1.4-storyforge.228" | "1.4-storyforge.227"
        | "1.4-storyforge.226" | "1.4-storyforge.225" | "1.4-storyforge.224"
        | "1.4-storyforge.223" | "1.4-storyforge.222" | "1.4-storyforge.221"
        | "1.4-storyforge.220" | "1.4-storyforge.219" | "1.4-storyforge.218"
        | "1.4-storyforge.217" | "1.4-storyforge.216" | "1.4-storyforge.215"
        | "1.4-storyforge.214" | "1.4-storyforge.213" => {
            releases_213_241::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.212" | "1.4-storyforge.211" | "1.4-storyforge.210"
        | "1.4-storyforge.209" | "1.4-storyforge.208" | "1.4-storyforge.207"
        | "1.4-storyforge.206" | "1.4-storyforge.205" | "1.4-storyforge.204"
        | "1.4-storyforge.203" | "1.4-storyforge.202" | "1.4-storyforge.201"
        | "1.4-storyforge.200" | "1.4-storyforge.199" | "1.4-storyforge.198"
        | "1.4-storyforge.197" | "1.4-storyforge.196" | "1.4-storyforge.195"
        | "1.4-storyforge.194" | "1.4-storyforge.193" | "1.4-storyforge.192"
        | "1.4-storyforge.191" | "1.4-storyforge.190" | "1.4-storyforge.189" => {
            releases_189_212::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.188" | "1.4-storyforge.187" | "1.4-storyforge.186"
        | "1.4-storyforge.185" | "1.4-storyforge.184" | "1.4-storyforge.183"
        | "1.4-storyforge.182" | "1.4-storyforge.181" | "1.4-storyforge.180"
        | "1.4-storyforge.179" | "1.4-storyforge.178" | "1.4-storyforge.177"
        | "1.4-storyforge.176" | "1.4-storyforge.175" | "1.4-storyforge.174"
        | "1.4-storyforge.173" | "1.4-storyforge.172" | "1.4-storyforge.171"
        | "1.4-storyforge.170" | "1.4-storyforge.169" | "1.4-storyforge.168"
        | "1.4-storyforge.167" | "1.4-storyforge.166" | "1.4-storyforge.165" => {
            releases_165_188::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.164" | "1.4-storyforge.163" | "1.4-storyforge.162"
        | "1.4-storyforge.161" | "1.4-storyforge.160" | "1.4-storyforge.159"
        | "1.4-storyforge.158" | "1.4-storyforge.157" | "1.4-storyforge.156"
        | "1.4-storyforge.155" | "1.4-storyforge.154" | "1.4-storyforge.153"
        | "1.4-storyforge.152" | "1.4-storyforge.151" | "1.4-storyforge.150"
        | "1.4-storyforge.149" | "1.4-storyforge.148" | "1.4-storyforge.147"
        | "1.4-storyforge.146" | "1.4-storyforge.145" | "1.4-storyforge.144"
        | "1.4-storyforge.143" | "1.4-storyforge.142" | "1.4-storyforge.141" => {
            releases_141_164::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.140" | "1.4-storyforge.139" | "1.4-storyforge.138"
        | "1.4-storyforge.137" | "1.4-storyforge.125" | "1.4-storyforge.136"
        | "1.4-storyforge.135" | "1.4-storyforge.134" | "1.4-storyforge.133"
        | "1.4-storyforge.132" | "1.4-storyforge.131" | "1.4-storyforge.130"
        | "1.4-storyforge.129" | "1.4-storyforge.128" | "1.4-storyforge.127"
        | "1.4-storyforge.126" | "1.4-storyforge.124" | "1.4-storyforge.123"
        | "1.4-storyforge.122" | "1.4-storyforge.121" | "1.4-storyforge.120"
        | "1.4-storyforge.119" | "1.4-storyforge.118" => {
            releases_118_140::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.117" | "1.4-storyforge.116" | "1.4-storyforge.115"
        | "1.4-storyforge.114" | "1.4-storyforge.113" | "1.4-storyforge.112"
        | "1.4-storyforge.111" | "1.4-storyforge.110" | "1.4-storyforge.109"
        | "1.4-storyforge.108" | "1.4-storyforge.107" | "1.4-storyforge.106"
        | "1.4-storyforge.105" | "1.4-storyforge.104" | "1.4-storyforge.103"
        | "1.4-storyforge.102" | "1.4-storyforge.101" | "1.4-storyforge.100"
        | "1.4-storyforge.99" | "1.4-storyforge.98" | "1.4-storyforge.97" | "1.4-storyforge.96"
        | "1.4-storyforge.95" | "1.4-storyforge.94" => {
            releases_94_117::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.93" | "1.4-storyforge.92" | "1.4-storyforge.91" | "1.4-storyforge.90"
        | "1.4-storyforge.88" | "1.4-storyforge.89" | "1.4-storyforge.85" | "1.4-storyforge.87"
        | "1.4-storyforge.86" | "1.4-storyforge.84" | "1.4-storyforge.83" | "1.4-storyforge.82"
        | "1.4-storyforge.81" | "1.4-storyforge.80" | "1.4-storyforge.79" | "1.4-storyforge.78"
        | "1.4-storyforge.77" | "1.4-storyforge.76" | "1.4-storyforge.75" | "1.4-storyforge.74"
        | "1.4-storyforge.73" | "1.4-storyforge.72" | "1.4-storyforge.71" | "1.4-storyforge.70" => {
            releases_70_93::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.69" | "1.4-storyforge.68" | "1.4-storyforge.67" | "1.4-storyforge.66"
        | "1.4-storyforge.65" | "1.4-storyforge.64" | "1.4-storyforge.63" | "1.4-storyforge.62"
        | "1.4-storyforge.61" | "1.4-storyforge.60" | "1.4-storyforge.59" | "1.4-storyforge.58"
        | "1.4-storyforge.57" | "1.4-storyforge.56" | "1.4-storyforge.55" | "1.4-storyforge.54"
        | "1.4-storyforge.53" | "1.4-storyforge.52" | "1.4-storyforge.51" | "1.4-storyforge.50"
        | "1.4-storyforge.49" | "1.4-storyforge.48" | "1.4-storyforge.47" | "1.4-storyforge.46" => {
            releases_46_69::matches(envelope, previous_version, current_version)
        }
        "1.4-storyforge.45" | "1.4-storyforge.44" => {
            releases_44_45::matches(envelope, previous_version, current_version)
        }
        _ => historical::matches(envelope, previous_version, current_version),
    }
}
