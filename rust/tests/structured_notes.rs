use emalpha_newspaper::parse;

#[test]
fn wrapped_prices_keep_their_unit_and_source() {
    let rows = "<tr><td>大白菜</td> <td>1.30</td></tr> ".repeat(14);
    let html = format!(
        "<html lang=en><div class=article><div class=article_content>
        <div><table>{rows}</table></div><p>单位：元/公斤</p><p>数据来源：农业农村部信息中心</p>
        <p>下一篇：市场</p></div></div>"
    );
    let text = parse(&html, "").text;
    assert!(
        text.ends_with("1.30\n\n单位：元/公斤\n\n数据来源：农业农村部信息中心"),
        "{text}"
    );
}

#[test]
fn labeled_list_keeps_lead_and_subject_across_rule() {
    let html = "<html lang=en><div class=article><div class=article_content>
        <p>其他消息</p><p>根据消费者投诉信息公示平台数据，新增1件消费者投诉公示，详情如下：</p>
        <p><b>被投诉企业：新零售有限公司</b><hr><ul>
        <li><b>投诉基本信息：</b>消费者反映其于十月在网上商城通过网购购买食品。</li>
        <li><b>投诉问题：</b>可能存在食品安全问题，要求赔偿损失。</li>
        <li><b>处理结果：</b>达成调解协议</li></ul></p>
        <p>注：投诉基本信息、投诉问题为当事人在全国平台投诉时自行填写。</p></div></div>";
    let text = parse(html, "").text;
    assert!(text.starts_with("根据消费者投诉信息公示平台数据，新增1件消费者投诉公示，详情如下：\n\n被投诉企业：新零售有限公司\n\n投诉基本信息："), "{text}");
}
