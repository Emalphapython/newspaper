use emalpha_newspaper::parse;
const FACT: &str = "Workers inspect the batteries at the first plant in the northern region.";
const BODY: &str =
    "The company has announced that it will build a factory in the northern region next year.";
const NEXT: &str =
    "Financial support for the new project will be provided by the regional development authority.";
#[test]
fn caption_adjacent_to_selected_prose() {
    for media in [
 format!("<table class='picture'><tr><td><img src='a.jpg'></td></tr><tr><td class='pCaption caption'><p>{FACT}</p></td></tr></table>"),
 format!("<div class='article-asset-image'><div class='asset-content'><div class='caption-img'><img src='a.jpg'><span>{FACT}</span></div></div></div>"),
 format!("<div class='story-image-wrap'><img src='a.jpg'><div class='article-img-caption-wrap'><div class='caption-content'><span>{FACT}</span><small>Staff photographer</small></div></div></div>"),
 format!("<div><div class='artimgwrp'><img src='a.jpg'><div class='iminfo'>{FACT}</div></div></div>"),
 format!("<figure><video></video><div class='art_video_caption_credit_wrapper'><div class='art_video_caption'><span>{FACT}</span></div><div>Staff photographer</div></div></figure>"),
 ]{
 let html=format!("<article>{media}<p>{BODY}</p><p>{NEXT}</p></article>");
 let text=parse(&html,"en").text;
 assert_eq!(text.matches(FACT).count(),1,"{media}: {text}");
 assert!(!text.contains("Staff photographer"));
 let hidden=html.replace(&media,&format!("<div hidden>{media}</div>"));
 assert!(!parse(&hidden,"en").text.contains(FACT));
 let repeated=html.replace(BODY,&format!("{FACT} {BODY}"));
 let twice=parse(&repeated,"en").text; assert_eq!(twice.matches(FACT).count(),1,"{media} {twice}");
 }
}
