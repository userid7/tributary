//! Seeded corpus generator: the hand-written core plus plausible filler pages.
//! Everything derives from `SEED`, so every run produces identical pages.

use super::hand::HAND;

pub const SEED: u64 = 0x7121_B07A;
pub const TOTAL_PAGES: usize = 2400;
pub const SPACES: &[(&str, &str)] = &[
    ("eng", "Engineering"),
    ("ops", "Operations"),
    ("hand", "Handbook"),
];

pub struct PageSpec {
    pub space: &'static str,
    pub title: String,
    pub markdown: String,
}

struct Rng(u64);

impl Rng {
    /// splitmix64: tiny, fast, good enough for fixture data.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Words ordered from most to least common; picked with weight 1/(rank+1) (Zipf, s = 1).
struct Zipf {
    words: Vec<&'static str>,
    cumulative: Vec<f64>,
}

impl Zipf {
    fn new(words: Vec<&'static str>) -> Self {
        let mut total = 0.0;
        let cumulative = (0..words.len())
            .map(|i| {
                total += 1.0 / (i as f64 + 1.0);
                total
            })
            .collect();
        Zipf { words, cumulative }
    }
    fn pick(&self, rng: &mut Rng) -> &'static str {
        let x = rng.unit() * self.cumulative[self.cumulative.len() - 1];
        let i = self.cumulative.partition_point(|&c| c < x);
        self.words[i.min(self.words.len() - 1)]
    }
}

const EN_COMMON: &str = "the of and to in for is on that with as are this be by it from at or an we will not can if all use when each but have has more should used also then see which they one new only after before into must other these than any their our about make so out up do over there some first need two how what where who your may such both while per between through during without within across because using";
const EN_TOPIC: &str = "team service customer data project release plan review process system user request report update issue change meeting task status owner priority api test build config server client page feature model queue cache index log metric alert dashboard ticket sprint backlog roadmap budget vendor contract invoice policy training document template draft schedule deadline milestone risk decision action summary agenda proposal estimate capacity quota limit timeout retry batch worker job pipeline schema table column query storage network latency throughput region cluster node container image version branch commit merge review pull approval access role permission session token email notification webhook integration export import archive search filter sort label tag group workspace project account billing plan tier usage trial onboarding feedback survey interview candidate offer salary benefit holiday office laptop badge parking lunch event workshop retro demo kickoff handover";
const ID_COMMON: &str = "yang dan di untuk dengan dari pada ini itu akan atau tidak ke dalam oleh sudah juga bisa harus ada sebagai setelah sebelum antara karena saat lebih semua setiap kami kita mereka anda jika agar telah sedang masih hanya dapat";
const ID_TOPIC: &str = "tim layanan pelanggan data proyek rilis rencana tinjauan proses sistem pengguna permintaan laporan perubahan masalah rapat tugas status pemilik prioritas pengujian server halaman fitur antrean log peringatan tiket target anggaran vendor kontrak faktur kebijakan pelatihan dokumen jadwal tenggat risiko keputusan tindakan ringkasan agenda usulan kapasitas batas waktu pekerja jaringan penyimpanan akses peran izin sesi surel notifikasi ekspor impor arsip pencarian kelompok akun tagihan paket penggunaan umpan balik survei wawancara kandidat gaji tunjangan libur kantor makan acara lokakarya kuartal evaluasi pembaruan penjualan keuangan pemasaran dukungan";

const CODENAMES: &[&str] = &[
    "Atlas", "Borealis", "Cinder", "Delta", "Ember", "Falcon", "Glacier", "Harbor", "Indigo",
    "Juniper", "Kestrel", "Lantern", "Meridian", "Nimbus", "Orchid", "Pioneer", "Quartz", "Raven",
    "Sierra", "Tundra", "Umbra", "Vertex", "Willow", "Xenon", "Yarrow", "Zephyr", "Anchor",
    "Beacon", "Compass", "Dune", "Echo", "Fjord", "Garnet", "Horizon", "Ivory", "Jade", "Kilo",
    "Lotus", "Mosaic", "Nova",
];
const KINDS_EN: &[&str] = &[
    "weekly sync",
    "design notes",
    "retro",
    "sprint plan",
    "kickoff",
    "status update",
    "vendor evaluation",
    "FAQ",
    "customer call",
    "workshop notes",
];
const KINDS_ID: &[&str] = &[
    "catatan rapat",
    "rencana sprint",
    "evaluasi vendor",
    "laporan mingguan",
    "tanya jawab",
    "ringkasan proyek",
];
const MONTHS: &[&str] = &[
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn build() -> Vec<PageSpec> {
    build_sized(TOTAL_PAGES)
}

/// More pages means more seeded filler only; the hand-written core and `build()` are unchanged.
pub fn build_sized(total: usize) -> Vec<PageSpec> {
    let mut rng = Rng(SEED);
    let en = Zipf::new(mix(&mut rng, EN_COMMON, EN_TOPIC));
    let id = Zipf::new(mix(&mut rng, ID_COMMON, ID_TOPIC));

    let mut pages: Vec<PageSpec> = Vec::with_capacity(total);
    let hand_titles: Vec<&str> = HAND.iter().map(|h| h.1).collect();
    for (i, (space, title, md)) in HAND.iter().enumerate() {
        let mut markdown = md.to_string();
        // A few hand pages are long, like real runbooks that grew over the years.
        if i % 9 == 0 {
            for _ in 0..30 {
                markdown.push_str(&format!("\n{}\n", paragraph(&mut rng, &en, 70)));
            }
        }
        pages.push(PageSpec {
            space,
            title: title.to_string(),
            markdown,
        });
    }

    // Titles first, so filler pages can link to pages that exist in their own space.
    let filler = total - pages.len();
    let mut titles: Vec<(&'static str, String, bool)> = Vec::with_capacity(filler);
    for n in 0..filler {
        let space = SPACES[n % SPACES.len()].0;
        let indo = space == "hand" && n % 2 == 0 || n % 7 == 0;
        let name = CODENAMES[rng.below(CODENAMES.len())];
        let kind = if indo {
            KINDS_ID[rng.below(KINDS_ID.len())]
        } else {
            KINDS_EN[rng.below(KINDS_EN.len())]
        };
        let title = format!("{name} {kind} {} 20{:02}-{}", MONTHS[n % 12], 20 + n % 6, n);
        titles.push((space, title, indo));
    }
    let mut by_space: std::collections::HashMap<&str, Vec<String>> = Default::default();
    for t in &titles {
        by_space.entry(t.0).or_default().push(t.1.clone());
    }
    for n in 0..filler {
        let (space, title, indo) = titles[n].clone();
        let vocab = if indo { &id } else { &en };
        let mut md = format!("# {title}\n\n{}\n", paragraph(&mut rng, vocab, 40));
        for h in 0..rng.below(4) + 1 {
            md.push_str(&format!(
                "\n## {}\n\n{}\n",
                heading(&mut rng, vocab),
                paragraph(&mut rng, vocab, 60)
            ));
            if h % 2 == 0 {
                md.push_str(&format!(
                    "\n- {}\n- {}\n- **{}**\n",
                    short(&mut rng, vocab),
                    short(&mut rng, vocab),
                    vocab.pick(&mut rng)
                ));
            }
        }
        if n % 5 == 0 {
            md.push_str(&format!(
                "\n```\n{} --{} {}\n```\n",
                vocab.pick(&mut rng),
                vocab.pick(&mut rng),
                rng.below(900)
            ));
        }
        // One link to a neighbour in the same space, sometimes to a hand-written page.
        let target = if n % 11 == 0 {
            hand_titles[rng.below(hand_titles.len())].to_string()
        } else {
            let same = &by_space[space];
            same[rng.below(same.len())].clone()
        };
        md.push_str(&format!("\nSee [[{target}]].\n"));
        pages.push(PageSpec {
            space,
            title,
            markdown: md,
        });
    }
    pages
}

fn mix(rng: &mut Rng, common: &'static str, topic: &'static str) -> Vec<&'static str> {
    // Common words stay at the top of the ranking; topic words are shuffled so rank is arbitrary but fixed.
    let mut topic: Vec<&str> = topic.split_whitespace().collect();
    for i in (1..topic.len()).rev() {
        topic.swap(i, rng.below(i + 1));
    }
    let mut words: Vec<&str> = common.split_whitespace().collect();
    // Interleave so topic words also reach the head of the distribution.
    for (i, w) in topic.into_iter().enumerate() {
        words.insert((i * 2 + 5).min(words.len()), w);
    }
    words
}

fn short(rng: &mut Rng, z: &Zipf) -> String {
    (0..4 + rng.below(4))
        .map(|_| z.pick(rng))
        .collect::<Vec<_>>()
        .join(" ")
}

fn heading(rng: &mut Rng, z: &Zipf) -> String {
    let h = short(rng, z);
    let mut c = h.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or(h)
}

fn paragraph(rng: &mut Rng, z: &Zipf, words: usize) -> String {
    let mut out = String::new();
    let mut left = words;
    while left > 0 {
        let n = (6 + rng.below(10)).min(left);
        let s = (0..n).map(|_| z.pick(rng)).collect::<Vec<_>>().join(" ");
        let mut c = s.chars();
        let first = c
            .next()
            .map(|f| f.to_uppercase().collect::<String>())
            .unwrap_or_default();
        out.push_str(&format!("{first}{}. ", c.as_str()));
        left -= n;
    }
    out.trim_end().to_string()
}
