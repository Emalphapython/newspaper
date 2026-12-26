use emalpha_newspaper::parse;

#[test]
fn join_editorial_blocks_across_photos_only_within_the_same_group() {
    let exhibitors = "日本企業では、複数の会社がロボットの研究成果を発表した。会場では研究者が新しい技術を紹介した。";
    let keynote = "基調講演では、NASAの研究者が月面探査の計画を説明した。宇宙飛行士が到着する前にロボットが地形を調べる。";
    let page = format!(
        "<div class='pbNested'>
          <div class='pbNested pbNestedWrapper'><div class='elem_paragraph wzg'><p>{exhibitors}</p></div></div>
          <div class='pbNested pbNestedWrapper'><div class='elem_pic'><p>会場の写真</p></div></div>
          <div class='pbNested pbNestedWrapper'><div class='elem_paragraph wzg'><p>{keynote}</p></div></div>
          <div class='pbNested pbNestedWrapper'><div class='elem_paragraph'><p>関連ニュースはこちらです。</p></div></div>
        </div>"
    );
    assert_eq!(
        parse(&page, "ja").text,
        format!("{exhibitors}\n\n{keynote}")
    );
}
