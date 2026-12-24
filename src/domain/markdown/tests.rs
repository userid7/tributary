use super::*;

const OBSIDIAN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/obsidian.md"
));

fn none(_: Option<&str>, _: &str) -> Option<String> {
    None
}

fn pages(space: Option<&str>, title: &str) -> Option<String> {
    match space {
        None => Some(format!("/p/{}", title.replace(' ', "-"))),
        Some("ops") => Some(format!("/ops/{}", title.replace(' ', "-"))),
        Some(_) => None, // hidden space: indistinguishable from a missing page
    }
}

fn link(title: &str) -> WikiLink {
    WikiLink {
        space_key: None,
        title: title.into(),
        heading: None,
        block: None,
        label: None,
    }
}

// normalise

#[test]
fn normalise_undoes_escaped_callouts_and_links() {
    assert_eq!(normalise("> \\[!NOTE]\n> hi\n"), "> [!NOTE]\n> hi\n");
    assert_eq!(normalise("> \\[!NOTE\\]\n> hi\n"), "> [!NOTE]\n> hi\n");
    assert_eq!(
        normalise("> \\[!warning\\]- T\n> hi\n"),
        "> [!warning]- T\n> hi\n"
    );
    assert_eq!(
        normalise("see \\[\\[Other page\\]\\] now\n"),
        "see [[Other page]] now\n"
    );
    assert_eq!(
        normalise("see \\[\\[Other page]] now\n"),
        "see [[Other page]] now\n"
    );
}

#[test]
fn normalise_undoes_escaped_kept_syntax() {
    assert_eq!(
        normalise("\\=\\=hi\\=\\= \\%\\%c\\%\\%\n"),
        "==hi== %%c%%\n"
    );
    assert_eq!(normalise("\\$x\\$ and \\$\\$y\\$\\$\n"), "$x$ and $$y$$\n");
    assert_eq!(normalise("text \\^blk-1\n"), "text ^blk-1\n");
    assert_eq!(normalise("a \\^\\[note\\] b\n"), "a ^[note] b\n");
    // a lone escaped dollar is a price, not math
    assert_eq!(normalise("costs \\$5\n"), "costs \\$5\n");
}

#[test]
fn normalise_collapses_blank_runs_outside_code_only() {
    assert_eq!(
        normalise("a\n\n\n\n| t |\n\n\nb\n\n\n"),
        "a\n\n| t |\n\nb\n"
    );
    let code = "```\na\n\n\nb\n```\n";
    assert_eq!(normalise(code), code);
}

#[test]
fn normalise_leaves_code_and_front_matter_alone() {
    let code = "```\n> \\[!NOTE]\n\\[\\[x]]\n```\n";
    assert_eq!(normalise(code), code);
    assert_eq!(
        normalise("a `\\[\\[x]]` b \\[\\[y]]\n"),
        "a `\\[\\[x]]` b [[y]]\n"
    );
    let fm = "---\nk: \\[\\[v]]\n\n\nz: 1\n---\n\nbody\n";
    assert_eq!(normalise(fm), fm);
}

#[test]
fn normalise_is_idempotent() {
    for s in [
        "> \\[!NOTE\\]\n\n\n\\[\\[a\\]\\] \\=\\=b\\=\\= \\^id\n",
        "",
        "\n\n",
        "x",
        "\\\\[\\[a]]\n",
    ] {
        let once = normalise(s);
        assert_eq!(normalise(&once), once, "input {s:?}");
    }
}

// wiki_links

#[test]
fn wiki_links_cover_every_form() {
    let got = wiki_links("[[A]] [[A#H]] [[A#^b1]] [[A|lbl]] [[ops:A]] [[ops:A#H|lbl]] [[Re: x]]");
    let expect = vec![
        link("A"),
        WikiLink {
            heading: Some("H".into()),
            ..link("A")
        },
        WikiLink {
            block: Some("b1".into()),
            ..link("A")
        },
        WikiLink {
            label: Some("lbl".into()),
            ..link("A")
        },
        WikiLink {
            space_key: Some("ops".into()),
            ..link("A")
        },
        WikiLink {
            space_key: Some("ops".into()),
            heading: Some("H".into()),
            label: Some("lbl".into()),
            ..link("A")
        },
        link("Re: x"),
    ];
    assert_eq!(got, expect);
}

#[test]
fn wiki_links_skip_code_and_comments() {
    let md = "`[[span]]`\n\n```\n[[fenced]]\n```\n\n~~~\n[[tilde]]\n~~~\n\n%% [[hidden]] %%\n\n[[real]]\n";
    assert_eq!(wiki_links(md), vec![link("real")]);
}

// headings

#[test]
fn headings_have_levels_text_and_unique_anchors() {
    let h =
        headings("# Title ^t\n\n## Rollback plan\n\n### `code` and **bold**\n\n## Rollback plan\n");
    let got: Vec<_> = h
        .iter()
        .map(|h| (h.level, h.text.as_str(), h.anchor.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            (1, "Title", "title"),
            (2, "Rollback plan", "rollback-plan"),
            (3, "code and bold", "code-and-bold"),
            (2, "Rollback plan", "rollback-plan-1"),
        ]
    );
}

#[test]
fn heading_anchors_match_rendered_ids() {
    let md = "# One\n\n## Two\n\n## Two\n\n> [!note]\n> ## In callout\n";
    let html = render(md, &none);
    for h in headings(md) {
        assert!(
            html.contains(&format!("id=\"{}\"", h.anchor)),
            "{} in {html}",
            h.anchor
        );
    }
}

// render

#[test]
fn render_drops_raw_html_and_front_matter() {
    let html = render(
        "---\nsecret: yes\n---\n\n<script>alert(1)</script>\n\nhi\n",
        &none,
    );
    assert!(!html.contains("<script"), "{html}");
    assert!(!html.contains("secret"), "{html}");
    assert!(html.contains("hi"));
}

/// Every `data-line` in the HTML, in order, with whether its box is checked.
fn task_lines(html: &str) -> Vec<(usize, bool)> {
    html.split("<input type=\"checkbox\"")
        .skip(1)
        .map(|chunk| {
            let tag = &chunk[..chunk.find('>').unwrap()];
            let line = tag.split("data-line=\"").nth(1).unwrap();
            (
                line[..line.find('"').unwrap()].parse().unwrap(),
                tag.contains("checked"),
            )
        })
        .collect()
}

#[test]
fn task_boxes_carry_the_source_line_of_their_marker() {
    let md = "---\ntitle: x\n---\n\n- [ ] one\n  - [x] nested\n    - [ ] deeper\n- plain\n- [ ] two\n\n1. [ ] numbered\n\n> - [ ] quoted\n";
    let html = render(md, &none);
    assert_eq!(
        task_lines(&html),
        vec![
            (5, false),
            (6, true),
            (7, false),
            (9, false),
            (11, false),
            (13, false)
        ],
        "{html}"
    );
    for (line, _) in task_lines(&html) {
        assert!(
            md.lines().nth(line - 1).unwrap().contains("[ ]")
                || md.lines().nth(line - 1).unwrap().contains("[x]")
        );
    }
    assert!(html.contains("<ul class=\"contains-task-list\">"), "{html}");
    assert!(
        html.contains("<li class=\"task-list-item\"><input"),
        "{html}"
    );
}

#[test]
fn task_markers_inside_code_are_not_boxes() {
    let md =
        "```\n- [ ] not a task\n```\n\n    - [ ] indented code\n\n- [ ] real\n\n`- [ ] inline`\n";
    let html = render(md, &none);
    assert_eq!(task_lines(&html), vec![(7, false)], "{html}");
}

#[test]
fn render_gfm_and_mermaid() {
    let html = render(
        "| a |\n|---|\n| 1 |\n\n- [x] done\n\n~~gone~~\n\n```mermaid\nA-->B\n```\n",
        &none,
    );
    assert!(
        html.contains("<table>") && html.contains("<del>") && html.contains("checkbox"),
        "{html}"
    );
    assert!(
        html.contains("<pre><code class=\"language-mermaid\">"),
        "{html}"
    );
}

#[test]
fn render_highlight_comment_block_id_and_math() {
    let html = render(
        "a ==hi== %%gone%% b ^blk\n\n$x$ and ^[inline note]\n",
        &none,
    );
    assert!(html.contains("<mark>hi</mark>"), "{html}");
    assert!(!html.contains("gone"), "{html}");
    assert!(html.contains("id=\"^blk\""), "{html}");
    assert!(
        html.contains("$x$") || html.contains("data-math-style"),
        "{html}"
    );
    assert!(html.contains("inline note"), "{html}");
}

#[test]
fn render_heading_block_id_keeps_both_anchors() {
    let html = render("## Steps ^s1\n", &none);
    assert!(
        html.contains("<h2 id=\"steps\"><a id=\"^s1\"></a>"),
        "{html}"
    );
}

#[test]
fn render_callout_fold_states() {
    let plain = render("> [!warning]\n> body\n", &none);
    assert!(
        plain.contains("<div class=\"callout callout-warning\" data-callout=\"warning\">"),
        "{plain}"
    );
    assert!(
        plain.contains(">Warning</div>") && !plain.contains("<details"),
        "{plain}"
    );

    let closed = render("> [!warning]- Before you deploy\n> body\n", &none);
    assert!(
        closed.contains("<details class=\"callout callout-warning\" data-callout=\"warning\">"),
        "{closed}"
    );
    assert!(
        closed.contains("<summary class=\"callout-title\">Before you deploy</summary>"),
        "{closed}"
    );
    assert!(!closed.contains(" open"), "{closed}");
    assert!(closed.trim_end().ends_with("</details>"), "{closed}");

    let open = render("> [!tip]+ Open one\n> body\n", &none);
    assert!(
        open.contains("<details class=\"callout callout-tip\" data-callout=\"tip\" open>"),
        "{open}"
    );

    let folded_no_title = render("> [!note]-\n> body\n", &none);
    assert!(
        folded_no_title.contains("<summary class=\"callout-title\">Note</summary>"),
        "{folded_no_title}"
    );
}

#[test]
fn render_callout_types_map_to_five_looks() {
    for (t, look) in [
        ("note", "note"),
        ("info", "note"),
        ("todo", "note"),
        ("abstract", "note"),
        ("quote", "note"),
        ("tip", "tip"),
        ("success", "tip"),
        ("example", "tip"),
        ("question", "important"),
        ("important", "important"),
        ("warning", "warning"),
        ("danger", "caution"),
        ("failure", "caution"),
        ("bug", "caution"),
        ("caution", "caution"),
    ] {
        let html = render(&format!("> [!{t}]\n> x\n"), &none);
        assert!(
            html.contains(&format!("callout callout-{look}\"")),
            "{t}: {html}"
        );
    }
}

#[test]
fn render_unknown_callout_is_a_note() {
    let html = render("> [!whatever]\n> x\n", &none);
    assert!(
        html.contains("callout callout-note\" data-callout=\"note\""),
        "{html}"
    );
    assert!(html.contains(">Note</div>"), "{html}");
}

#[test]
fn render_wiki_links_resolve_with_anchors_and_labels() {
    let target_md = "## Rollback plan\n\n### `code` & **bold**\n\nStep three ^b1\n";
    let target_html = render(target_md, &pages);
    let target_headings = headings(target_md);
    assert!(target_html.contains(&format!("id=\"{}\"", target_headings[0].anchor)));
    assert!(target_html.contains(&format!("id=\"{}\"", target_headings[1].anchor)));
    assert!(target_html.contains("id=\"^b1\""));

    let html = render(
        "[[Deploy guide]] [[Deploy guide#Rollback plan|go back]] [[Deploy guide#code & bold]] [[Deploy guide#^b1]] [[Deploy guide#^b1|step 3]] [[ops:Rota]] [[#Local]] [[#^loc|here]]",
        &pages,
    );
    assert!(
        html.contains("<a class=\"wikilink\" href=\"/p/Deploy-guide\">Deploy guide</a>"),
        "{html}"
    );
    assert!(
        html.contains(&format!(
            "href=\"/p/Deploy-guide#{}\">go back</a>",
            target_headings[0].anchor
        )),
        "{html}"
    );
    assert!(
        html.contains(&format!(
            "href=\"/p/Deploy-guide#{}\">Deploy guide &gt; code &amp; bold</a>",
            target_headings[1].anchor
        )),
        "{html}"
    );
    assert!(
        html.contains("href=\"/p/Deploy-guide#%5Eb1\">Deploy guide</a>"),
        "{html}"
    );
    assert!(
        html.contains("href=\"/p/Deploy-guide#%5Eb1\">step 3</a>"),
        "{html}"
    );
    assert!(html.contains("href=\"/ops/Rota\">Rota</a>"), "{html}");
    assert!(
        html.contains("<a class=\"wikilink\" href=\"#local\">Local</a>"),
        "{html}"
    );
    assert!(
        html.contains("<a class=\"wikilink\" href=\"#%5Eloc\">here</a>"),
        "{html}"
    );
}

#[test]
fn render_missing_link_is_a_span_not_an_error() {
    let html = render("[[Nope]] and [[Deploy guide#Intro]]", &none);
    assert!(
        html.contains("<span class=\"wikilink wikilink-missing\" data-title=\"Nope\">Nope</span>"),
        "{html}"
    );
    assert!(html.contains(">Deploy guide &gt; Intro</span>"), "{html}");
}

#[test]
fn render_hidden_space_link_equals_missing_link() {
    // "secret" exists for the resolver but is hidden: same output as a space that does not exist.
    let hidden = render("[[secret:Plan]]", &pages);
    let missing = render("[[nosuch:Plan]]", &pages);
    assert_eq!(
        hidden.replace("secret", "X"),
        missing.replace("nosuch", "X")
    );
    assert!(
        hidden.contains("wikilink-missing") && !hidden.contains("href"),
        "{hidden}"
    );
}

#[test]
fn render_escapes_link_text() {
    let html = render("[[A<b>|x<i>]]", &none);
    assert!(!html.contains("<i>") && !html.contains("<b>"), "{html}");
}

// fixture round trip

#[test]
fn obsidian_fixture_survives_normalise_byte_for_byte() {
    assert_eq!(normalise(OBSIDIAN), OBSIDIAN);
    for kept in [
        "---\ntitle: Release checklist",
        "[[Deploy guide#^step-3]]",
        "[[ops:On-call rota]]",
        "> [!warning]- Before you deploy",
        "==highlighted==",
        "%% a hidden comment %%",
        "$E = mc^2$",
        "$$\n\\int_0^1",
        "^para-1",
        "^[kept as written]",
        "> \\[!NOTE] and \\[\\[not a link]] stay inside code ==as is== ^x",
    ] {
        assert!(normalise(OBSIDIAN).contains(kept), "lost {kept:?}");
    }
}

#[test]
fn escaped_editor_output_normalises_to_the_fixture() {
    let escaped = OBSIDIAN
        .replace("[[", "\\[\\[")
        .replace("]]", "\\]\\]")
        .replace("> [!NOTE]\n> Run", "> \\[!NOTE\\]\n> Run")
        .replace("==highlighted==", "\\=\\=highlighted\\=\\=")
        .replace("%% a hidden comment %%", "\\%\\% a hidden comment \\%\\%")
        .replace("block id. ^para-1", "block id. \\^para-1")
        // the editor also pads blank lines around lists
        .replace("## Steps\n", "## Steps\n\n\n")
        // but code stays exactly as written
        .replace("not a link\\]\\]", "not a link]]");
    assert_eq!(normalise(&escaped), OBSIDIAN);
    assert_eq!(normalise(&normalise(&escaped)), normalise(&escaped));
}

#[test]
fn obsidian_fixture_renders_and_lists_its_links() {
    let html = render(OBSIDIAN, &pages);
    assert!(
        !html.contains("hidden comment") && !html.contains("aliases"),
        "{html}"
    );
    assert_eq!(wiki_links(OBSIDIAN).len(), 5);
    assert_eq!(headings(OBSIDIAN).len(), 2);
}

/// What a plain Tiptap (no Obsidian nodes) emits for `See [[Page]] and [[eng:Other|label]]`; agents and
/// pages from before the Obsidian nodes still send it.
#[test]
fn editor_escaped_links_are_restored() {
    let editor_out = "See \\[\\[Page\\]\\] and \\[\\[eng:Other|label\\]\\]\n\n\n\nend";
    assert_eq!(
        normalise(editor_out),
        "See [[Page]] and [[eng:Other|label]]\n\nend\n"
    );
}

/// The Rust half of the editor round-trip seam: the standard Markdown fixtures that Tiptap
/// reproduces unchanged (web/src/editor/roundtrip.test.js, including obsidian.md) are also left alone by the server.
#[test]
fn fixtures_survive_the_normaliser() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/src/editor/fixtures");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let md = std::fs::read_to_string(&path).unwrap();
        assert_eq!(normalise(&md), md, "{} changed", path.display());
        seen += 1;
    }
    assert!(seen >= 6);
}

/// Math and comment blocks are kept as written: no unescaping, no blank-line collapsing.
#[test]
fn normalise_keeps_math_and_comment_blocks_verbatim() {
    let md = "$$\na \\[\\[ b\n\n\n\\= c\n$$\n\n%%\nnote \\[\\[x\n\n\n\nmore\n%%\n\nafter \\[\\[Page\\]\\]\n";
    let want = md.replace("after \\[\\[Page\\]\\]", "after [[Page]]");
    assert_eq!(normalise(md), want);
    assert_eq!(normalise(&want), want);
}

/// Everything Obsidian-specific in the editor fixture is kept by the server and still safe to render.
#[test]
fn editor_obsidian_fixture_is_kept_and_renders_safely() {
    let md = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("web/src/editor/fixtures/obsidian.md"),
    )
    .unwrap();
    assert_eq!(normalise(&md), md);
    let html = render(&md, &pages);
    assert!(
        html.contains("<details class=\"callout callout-caution\""),
        "{html}"
    );
    assert!(html.contains("<mark>highlighted</mark>"), "{html}");
    assert!(
        !html.contains("multi-line") && !html.contains("hidden comment"),
        "{html}"
    );
    assert!(!html.contains("Deploy day"), "{html}");
}

#[test]
fn render_callouts_and_obsidian_syntax_cannot_inject_html() {
    let html = render(
        "> [!note]- <img src=x onerror=alert(1)> <script>alert(2)</script>\n> <b onclick=x>body</b> ==<i>m</i>== [[<u>t</u>|\"><svg onload=x>]]\n\n> [!\"onmouseover=\"x]\n> y\n\n---\ntitle: <script>alert(3)</script>\n---\n\n$<script>x</script>$ %%<script>%%\n",
        &pages,
    );
    for bad in [
        "<script",
        "<img",
        "<svg",
        "<u>",
        "<b ",
        "onerror=alert",
        "onclick=",
    ] {
        assert!(!html.contains(bad), "{bad}: {html}");
    }
    assert!(!html.contains("\"onmouseover="), "{html}");
}

// plain_mention

#[test]
fn has_plain_mention_ignores_links_code_comments_and_front_matter() {
    let md = "---\ntitle: Deploy guide\n---\n\n```md\nDeploy guide\n```\n\n`Deploy guide` and [[Deploy guide]] and [[Deploy guide|other]] and [Deploy guide](https://example.com) and %%Deploy guide%% and Deploy guides.\n";
    assert!(!has_plain_mention(md, "Deploy guide"));
    assert!(!has_plain_mention("See Deploy guide.", ""));
    assert!(!has_plain_mention("See Deploy guide.", "   "));
    assert!(has_plain_mention(
        "After `Deploy guide` see deploy guide here.",
        "Deploy guide"
    ));
}

#[test]
fn link_first_mention_replaces_first_only_with_casing_label_and_skips_protected_spans() {
    let md = "```\nDeploy guide\n```\n\nSkip `Deploy guide`, [[Deploy guide]], [Deploy guide](https://x), and Deploy guides.\n\nRead the deploy guide before the second Deploy guide.\n";
    let linked = link_first_mention(md, None, "Deploy guide").expect("should link");
    assert_eq!(
        linked,
        "```\nDeploy guide\n```\n\nSkip `Deploy guide`, [[Deploy guide]], [Deploy guide](https://x), and Deploy guides.\n\nRead the [[Deploy guide|deploy guide]] before the second Deploy guide.\n"
    );

    // Exact casing omits the |label.
    let exact = link_first_mention("See Deploy guide and deploy guide.", None, "Deploy guide")
        .expect("should link");
    assert_eq!(exact, "See [[Deploy guide]] and deploy guide.");

    // Cross-space prefix when linking to another space.
    let cross =
        link_first_mention("See deploy guide.", Some("eng"), "Deploy guide").expect("should link");
    assert_eq!(cross, "See [[eng:Deploy guide|deploy guide]].");

    let cross_exact =
        link_first_mention("See Deploy guide.", Some("eng"), "Deploy guide").expect("should link");
    assert_eq!(cross_exact, "See [[eng:Deploy guide]].");
}

#[test]
fn has_raw_html_detects_dropped_html_outside_code_and_front_matter() {
    assert!(has_raw_html("<div>hello</div>\n"));
    assert!(has_raw_html("text <span>hi</span>\n"));
    assert!(has_raw_html("> [!note]\n> <b>bold</b>\n"));
    assert!(!has_raw_html("# Plain heading\n\nJust **markdown**.\n"));
    assert!(!has_raw_html("`<div>`\n\n```html\n<div>x</div>\n```\n"));
    assert!(!has_raw_html("---\ntitle: <div>\n---\n\nbody\n"));
    assert!(!has_raw_html("See <https://example.com>.\n"));
}

// @mentions

#[test]
fn mentions_parse_boundaries_contexts_and_case() {
    // Start of line, after punctuation, duplicates, uppercase, dashes & digits, boundaries.
    assert_eq!(
        mentions("@alice ping (@Bob), \"@carol-2\"! @Alice\n@dave."),
        vec!["alice", "bob", "carol-2", "dave"]
    );
    // Emails and word-char prefixes/suffixes never match.
    assert_eq!(
        mentions(
            "email a@b.com foo@alice alice@bar.com a_@alice @alice_2 @a @123456789012345678901234567890123"
        ),
        Vec::<String>::new()
    );
    // 2 and 32 char bounds match.
    let u2 = "ab";
    let u32 = "a2345678901234567890123456789012";
    assert_eq!(mentions(&format!("@{u2} @{u32}")), vec![u2, u32]);

    // Front matter, fenced code (backtick and tilde), inline code, math, comments, links, wiki links, images.
    let md = "\
---
author: @fm-user
---

`@inline` and ``@double``

```rust
@fenced-backtick
```

~~~
@fenced-tilde
~~~

$$
@math-block

@math-block-2
$$

$@inline-math$

%%
@comment-block

@comment-block-2
%%

%% @inline-comment %%

[link](https://example.com/@in-url)
<https://example.com/@autolink>
https://example.com/@bare-url
www.example.com/@www-url
![alt @in-img](https://example.com/@img-url.png)
[[Page|@in-wiki]]

Real: @real-user and **@bold-user** and\n@next-line
";
    assert_eq!(mentions(md), vec!["real-user", "bold-user", "next-line"]);
}

#[test]
fn render_with_mentions_wraps_existing_users_and_leaves_unknown_plain() {
    let exists = |u: &str| matches!(u, "alice" | "bob-1");
    let md = "Hi @Alice, @bob-1, @unknown, a@b.com, `@alice`, https://example.com/@alice.";
    let html = render_with_mentions(md, &none, &exists);
    assert!(
        html.contains("<span class=\"mention\" data-username=\"alice\">@alice</span>"),
        "{html}"
    );
    assert!(
        html.contains("<span class=\"mention\" data-username=\"bob-1\">@bob-1</span>"),
        "{html}"
    );
    assert!(html.contains("@unknown"), "{html}");
    assert!(!html.contains("data-username=\"unknown\""), "{html}");
    assert!(html.contains("<code>@alice</code>"), "{html}");
    assert!(!html.contains("https://example.com/<span"), "{html}");
}
