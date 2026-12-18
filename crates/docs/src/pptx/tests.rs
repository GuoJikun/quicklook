use std::io::{Cursor, Write};

use super::*;
use zip::write::SimpleFileOptions;

const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REL_BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn theme_xml() -> String {
    format!(
        r#"<a:theme xmlns:a="{NS_A}" name="Test">
  <a:themeElements>
    <a:clrScheme name="Test">
      <a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>
      <a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="44546A"/></a:dk2>
      <a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>
      <a:accent1><a:srgbClr val="4472C4"/></a:accent1>
      <a:accent2><a:srgbClr val="ED7D31"/></a:accent2>
      <a:accent3><a:srgbClr val="A5A5A5"/></a:accent3>
      <a:accent4><a:srgbClr val="FFC000"/></a:accent4>
      <a:accent5><a:srgbClr val="5B9BD5"/></a:accent5>
      <a:accent6><a:srgbClr val="70AD47"/></a:accent6>
      <a:hlink><a:srgbClr val="0563C1"/></a:hlink>
      <a:folHlink><a:srgbClr val="954F72"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="Test">
      <a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/></a:majorFont>
      <a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/></a:minorFont>
    </a:fontScheme>
    <a:fmtScheme name="Test">
      <a:fillStyleLst>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
      </a:fillStyleLst>
      <a:lnStyleLst>
        <a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>
      </a:lnStyleLst>
      <a:bgFillStyleLst>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
      </a:bgFillStyleLst>
    </a:fmtScheme>
  </a:themeElements>
</a:theme>"#
    )
}

fn presentation_xml() -> String {
    format!(
        r#"<p:presentation xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}">
  <p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst>
  <p:sldSz cx="9144000" cy="6858000"/>
  <p:defaultTextStyle>
    <a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr>
  </p:defaultTextStyle>
</p:presentation>"#
    )
}

fn presentation_rels() -> String {
    format!(
        r#"<Relationships xmlns="{NS_REL}">
  <Relationship Id="rId1" Type="{REL_BASE}/slide" Target="slides/slide1.xml"/>
  <Relationship Id="rId2" Type="{REL_BASE}/theme" Target="theme/theme1.xml"/>
</Relationships>"#
    )
}

fn root_rels() -> String {
    format!(
        r#"<Relationships xmlns="{NS_REL}">
  <Relationship Id="rId1" Type="{REL_BASE}/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#
    )
}

fn slide_xml() -> String {
    format!(
        r#"<p:sld xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}">
  <p:cSld>
    <p:bg><p:bgPr><a:solidFill><a:srgbClr val="EEF2F7"/></a:solidFill></p:bgPr></p:bg>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
        <p:spPr/>
        <p:txBody>
          <a:bodyPr/>
          <a:lstStyle/>
          <a:p><a:r><a:rPr lang="zh-CN" sz="3200" b="1"/><a:t>测试标题</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="3" name="Oval"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="100000" y="200000"/><a:ext cx="300000" cy="150000"/></a:xfrm>
          <a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>
        </p:spPr>
        <p:style>
          <a:lnRef idx="1"><a:schemeClr val="accent1"/></a:lnRef>
          <a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef>
          <a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef>
          <a:fontRef idx="minor"><a:schemeClr val="tx1"/></a:fontRef>
        </p:style>
        <p:txBody>
          <a:bodyPr/>
          <a:lstStyle/>
          <a:p><a:r><a:rPr lang="en-US"/><a:t>Hello</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
      <p:grpSp>
        <p:nvGrpSpPr><p:cNvPr id="4" name="Group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
        <p:grpSpPr>
          <a:xfrm>
            <a:off x="1000000" y="1000000"/><a:ext cx="400" cy="400"/>
            <a:chOff x="0" y="0"/><a:chExt cx="200" cy="200"/>
          </a:xfrm>
        </p:grpSpPr>
        <p:sp>
          <p:nvSpPr><p:cNvPr id="5" name="Child"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
          <p:spPr>
            <a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>
            <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
            <a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>
          </p:spPr>
        </p:sp>
      </p:grpSp>
      <p:grpSp>
        <p:nvGrpSpPr><p:cNvPr id="10" name="FillGroup"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
        <p:grpSpPr>
          <a:xfrm>
            <a:off x="3000000" y="1000000"/><a:ext cx="200" cy="200"/>
            <a:chOff x="0" y="0"/><a:chExt cx="200" cy="200"/>
          </a:xfrm>
          <a:solidFill><a:srgbClr val="123456"/></a:solidFill>
        </p:grpSpPr>
        <p:sp>
          <p:nvSpPr><p:cNvPr id="11" name="GroupFillChild"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
          <p:spPr>
            <a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>
            <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
            <a:grpFill/>
          </p:spPr>
        </p:sp>
      </p:grpSp>
      <p:pic>
        <p:nvPicPr><p:cNvPr id="6" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>
        <p:blipFill>
          <a:blip r:embed="rId2"/>
          <a:srcRect l="10000" t="0" r="0" b="0"/>
          <a:stretch><a:fillRect/></a:stretch>
        </p:blipFill>
        <p:spPr>
          <a:xfrm><a:off x="2000000" y="1000000"/><a:ext cx="500000" cy="250000"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </p:spPr>
      </p:pic>
    </p:spTree>
  </p:cSld>
</p:sld>"#
    )
}

fn slide_rels() -> String {
    format!(
        r#"<Relationships xmlns="{NS_REL}">
  <Relationship Id="rId1" Type="{REL_BASE}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="{REL_BASE}/image" Target="../media/image1.png"/>
  <Relationship Id="rId3" Type="{REL_BASE}/notesSlide" Target="../notesSlides/notesSlide1.xml"/>
</Relationships>"#
    )
}

fn layout_xml() -> String {
    format!(
        r#"<p:sldLayout xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="500000" y="300000"/><a:ext cx="6000000" cy="800000"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </p:spPr>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="99" name="LayoutDecor"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
          <a:solidFill><a:srgbClr val="00FF00"/></a:solidFill>
        </p:spPr>
      </p:sp>
    </p:spTree>
  </p:cSld>
</p:sldLayout>"#
    )
}

fn layout_rels() -> String {
    format!(
        r#"<Relationships xmlns="{NS_REL}">
  <Relationship Id="rId1" Type="{REL_BASE}/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#
    )
}

fn master_xml() -> String {
    format!(
        r#"<p:sldMaster xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Body"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="500000" y="1500000"/><a:ext cx="6000000" cy="3000000"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </p:spPr>
        <p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr/></a:p></p:txBody>
      </p:sp>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:txStyles>
    <p:titleStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle>
    <p:bodyStyle><a:lvl1pPr marL="342900" indent="-342900"><a:buChar char="&#8226;"/><a:defRPr sz="2000"/></a:lvl1pPr></p:bodyStyle>
    <p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:otherStyle>
  </p:txStyles>
</p:sldMaster>"#
    )
}

fn master_rels() -> String {
    format!(
        r#"<Relationships xmlns="{NS_REL}">
  <Relationship Id="rId1" Type="{REL_BASE}/theme" Target="../theme/theme1.xml"/>
</Relationships>"#
    )
}

fn notes_xml() -> String {
    format!(
        r#"<p:notes xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Notes"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
        <p:spPr/>
        <p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>备注内容</a:t></a:r></a:p></p:txBody>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="3" name="Slide Number"/><p:cNvSpPr/><p:nvPr><p:ph type="sldNum" idx="10"/></p:nvPr></p:nvSpPr>
        <p:spPr/>
        <p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:fld type="slidenum"><a:t>1</a:t></a:fld></a:p></p:txBody>
      </p:sp>
    </p:spTree>
  </p:cSld>
</p:notes>"#
    )
}

fn fixture_files() -> Vec<(String, Vec<u8>)> {
    vec![
        ("_rels/.rels".to_string(), root_rels().into_bytes()),
        (
            "ppt/presentation.xml".to_string(),
            presentation_xml().into_bytes(),
        ),
        (
            "ppt/_rels/presentation.xml.rels".to_string(),
            presentation_rels().into_bytes(),
        ),
        ("ppt/theme/theme1.xml".to_string(), theme_xml().into_bytes()),
        (
            "ppt/slides/slide1.xml".to_string(),
            slide_xml().into_bytes(),
        ),
        (
            "ppt/slides/_rels/slide1.xml.rels".to_string(),
            slide_rels().into_bytes(),
        ),
        (
            "ppt/slideLayouts/slideLayout1.xml".to_string(),
            layout_xml().into_bytes(),
        ),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_string(),
            layout_rels().into_bytes(),
        ),
        (
            "ppt/slideMasters/slideMaster1.xml".to_string(),
            master_xml().into_bytes(),
        ),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".to_string(),
            master_rels().into_bytes(),
        ),
        (
            "ppt/notesSlides/notesSlide1.xml".to_string(),
            notes_xml().into_bytes(),
        ),
        (
            "ppt/media/image1.png".to_string(),
            vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4],
        ),
    ]
}

fn write_zip_fixture(tag: &str, files: Vec<(String, Vec<u8>)>) -> String {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, bytes) in files {
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    let path = std::env::temp_dir().join(format!(
        "quicklook-pptx-{tag}-{}-{}.pptx",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().to_string()
}

fn fixture_with_overrides(tag: &str, overrides: &[(&str, Vec<u8>)]) -> String {
    let mut files = fixture_files();
    for (name, bytes) in overrides {
        if let Some(entry) = files.iter_mut().find(|(n, _)| n == name) {
            entry.1 = bytes.clone();
        } else {
            files.push(((*name).to_string(), bytes.clone()));
        }
    }
    write_zip_fixture(tag, files)
}

fn build_fixture() -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, bytes) in fixture_files() {
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn parses_strict_ooxml_relationship_namespace() {
    const NS_R_STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    const REL_STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    let swap = |s: String| s.replace(NS_R, NS_R_STRICT).replace(REL_BASE, REL_STRICT);
    let path = fixture_with_overrides(
        "strict",
        &[
            ("_rels/.rels", swap(root_rels()).into_bytes()),
            (
                "ppt/presentation.xml",
                swap(presentation_xml()).into_bytes(),
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                swap(presentation_rels()).into_bytes(),
            ),
            ("ppt/slides/slide1.xml", swap(slide_xml()).into_bytes()),
            (
                "ppt/slides/_rels/slide1.xml.rels",
                swap(slide_rels()).into_bytes(),
            ),
            (
                "ppt/slideLayouts/slideLayout1.xml",
                swap(layout_xml()).into_bytes(),
            ),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
                swap(layout_rels()).into_bytes(),
            ),
            (
                "ppt/slideMasters/slideMaster1.xml",
                swap(master_xml()).into_bytes(),
            ),
            (
                "ppt/slideMasters/_rels/slideMaster1.xml.rels",
                swap(master_rels()).into_bytes(),
            ),
        ],
    );
    let deck = read_pptx(&path).expect("strict pptx should parse");
    assert_eq!(deck.slides.len(), 1);
    assert_eq!(
        deck.slides[0].nodes.iter().filter(|n| n.id == "2").count(),
        1
    );
    let title = deck.slides[0].nodes.iter().find(|n| n.id == "2").unwrap();
    assert_eq!(
        title.text.as_ref().unwrap().paragraphs[0].runs[0].text,
        "测试标题"
    );
    let pic = deck.slides[0]
        .nodes
        .iter()
        .find(|n| n.id == "6")
        .expect("picture");
    assert_eq!(pic.node_type, PptxNodeType::Picture);
    assert!(pic.src.is_some(), "strict r:embed should resolve media");
    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}

#[test]
fn decodes_utf16_xml_parts_end_to_end() {
    let encode_utf16 = |text: &str, little_endian: bool, bom: bool| -> Vec<u8> {
        let mut out = Vec::new();
        if bom {
            if little_endian {
                out.extend_from_slice(&[0xFF, 0xFE]);
            } else {
                out.extend_from_slice(&[0xFE, 0xFF]);
            }
        }
        for unit in text.encode_utf16() {
            if little_endian {
                out.extend_from_slice(&unit.to_le_bytes());
            } else {
                out.extend_from_slice(&unit.to_be_bytes());
            }
        }
        out
    };
    let path = fixture_with_overrides(
        "utf16",
        &[
            (
                "ppt/presentation.xml",
                encode_utf16(&presentation_xml(), true, true),
            ),
            (
                "ppt/slides/slide1.xml",
                encode_utf16(&slide_xml(), false, true),
            ),
            (
                "ppt/theme/theme1.xml",
                encode_utf16(&theme_xml(), true, false),
            ),
        ],
    );
    let deck = read_pptx(&path).expect("utf16 presentation parts should parse");
    assert_eq!(deck.slides.len(), 1);
    let title = deck.slides[0].nodes.iter().find(|n| n.id == "2").unwrap();
    assert_eq!(
        title.text.as_ref().unwrap().paragraphs[0].runs[0].text,
        "测试标题"
    );
    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}

#[test]
fn marks_hidden_slides_without_dropping_them() {
    let second = slide_xml().replace("<p:sld ", "<p:sld show=\"0\" ");
    let pres = presentation_xml().replace(
        "<p:sldIdLst><p:sldId id=\"256\" r:id=\"rId1\"/></p:sldIdLst>",
        "<p:sldIdLst><p:sldId id=\"256\" r:id=\"rId1\"/><p:sldId id=\"257\" r:id=\"rId3\"/></p:sldIdLst>",
    );
    let pres_rels = presentation_rels().replace(
        "</Relationships>",
        "<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide2.xml\"/></Relationships>",
    );
    let second_rels = slide_rels().replace("notesSlide1.xml", "notesSlide2.xml");
    let path = fixture_with_overrides(
        "hidden",
        &[
            ("ppt/presentation.xml", pres.into_bytes()),
            ("ppt/_rels/presentation.xml.rels", pres_rels.into_bytes()),
            ("ppt/slides/slide2.xml", second.into_bytes()),
            ("ppt/slides/_rels/slide2.xml.rels", second_rels.into_bytes()),
        ],
    );
    let deck = read_pptx(&path).expect("two-slide fixture");
    assert_eq!(deck.slides.len(), 2);
    assert!(!deck.slides[0].hidden);
    assert!(deck.slides[1].hidden);
    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}

#[test]
fn applies_theme_effect_ref_and_object_defaults_to_shapes() {
    let theme = theme_xml().replace(
        "</a:fmtScheme>",
        r#"    <a:effectStyleLst>
      <a:effectStyle><a:effectLst/></a:effectStyle>
      <a:effectStyle>
        <a:effectLst>
          <a:outerShdw blurRad="40000" dist="20000" dir="0">
            <a:schemeClr val="phClr"><a:alpha val="50000"/></a:schemeClr>
          </a:outerShdw>
        </a:effectLst>
      </a:effectStyle>
    </a:effectStyleLst>
  </a:fmtScheme>"#,
    );
    // 把 objectDefaults 插入到 theme 根内（themeElements 之后）
    let theme = theme.replace(
        "</a:theme>",
        r#"  <a:objectDefaults>
          <a:spDef>
            <a:spPr>
              <a:solidFill><a:schemeClr val="accent2"/></a:solidFill>
              <a:ln w="25400"><a:solidFill><a:schemeClr val="accent3"/></a:solidFill></a:ln>
              <a:effectLst><a:glow rad="63500"><a:srgbClr val="00FF00"/></a:glow></a:effectLst>
            </a:spPr>
          </a:spDef>
        </a:objectDefaults>
      </a:theme>"#,
    );
    let slide = slide_xml().replace(
        "</p:spTree>",
        r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="20" name="RefEffect"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </p:spPr>
        <p:style>
          <a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef>
          <a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef>
          <a:effectRef idx="2"><a:schemeClr val="accent1"/></a:effectRef>
          <a:fontRef idx="minor"><a:schemeClr val="tx1"/></a:fontRef>
        </p:style>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="21" name="Defaults"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="100" y="0"/><a:ext cx="100" cy="100"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </p:spPr>
      </p:sp>
    </p:spTree>"#,
    );
    let path = fixture_with_overrides(
        "effects",
        &[
            ("ppt/theme/theme1.xml", theme.into_bytes()),
            ("ppt/slides/slide1.xml", slide.into_bytes()),
        ],
    );
    let deck = read_pptx(&path).expect("effects fixture");
    let ref_effect = deck.slides[0].nodes.iter().find(|n| n.id == "20").unwrap();
    let shadow = ref_effect.shadow.as_ref().expect("effectRef shadow");
    assert_eq!(shadow.color, "rgba(68, 114, 196, 0.5)");
    assert_eq!(shadow.blur_emu, 40_000.0);
    assert!((shadow.offset_x_emu - 20_000.0).abs() < 1e-6);
    assert!(ref_effect.glow.is_none());

    let defaults = deck.slides[0].nodes.iter().find(|n| n.id == "21").unwrap();
    assert!(matches!(
        defaults.fill,
        Some(PptxFill::Solid { ref color }) if color == "#ED7D31"
    ));
    assert_eq!(
        defaults.stroke.as_ref().map(|s| s.color.as_str()),
        Some("#A5A5A5")
    );
    let glow = defaults.glow.as_ref().expect("objectDefaults glow");
    assert_eq!(glow.color, "#00FF00");
    assert_eq!(glow.radius_emu, 63_500.0);
    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}

#[test]
fn parses_minimal_pptx_with_inheritance_media_and_notes() {
    let bytes = build_fixture();
    let path = std::env::temp_dir().join(format!(
        "quicklook-pptx-test-{}-{}.pptx",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, bytes).unwrap();
    let path_str = path.to_string_lossy().to_string();

    let deck = read_pptx(&path_str).unwrap();
    assert_eq!(deck.width_emu, 9_144_000.0);
    assert_eq!(deck.height_emu, 6_858_000.0);
    assert_eq!(deck.slides.len(), 1);
    let slide = &deck.slides[0];
    assert_eq!(slide.index, 0);
    assert!(matches!(
        slide.background,
        Some(PptxFill::Solid { ref color }) if color == "#EEF2F7"
    ));

    let layout_decor = slide
        .nodes
        .iter()
        .find(|n| n.id == "l-99")
        .expect("layout non-placeholder shape should be rendered");
    assert_eq!(layout_decor.w, 100.0);
    assert!(matches!(
        layout_decor.fill,
        Some(PptxFill::Solid { ref color }) if color == "#00FF00"
    ));

    let title = slide.nodes.iter().find(|n| n.id == "2").unwrap();
    assert_eq!(
        (title.x, title.y, title.w, title.h),
        (500_000.0, 300_000.0, 6_000_000.0, 800_000.0)
    );
    assert_eq!(title.preset.as_deref(), Some("rect"));
    let title_text = title.text.as_ref().unwrap();
    assert_eq!(title_text.paragraphs.len(), 1);
    assert_eq!(title_text.paragraphs[0].align, PptxAlign::Center);
    let title_run = &title_text.paragraphs[0].runs[0];
    assert_eq!(title_run.text, "测试标题");
    assert_eq!(title_run.size_pt, 32.0);
    assert!(title_run.bold);
    assert_eq!(title_run.font_family.as_deref(), Some("Calibri"));

    let oval = slide.nodes.iter().find(|n| n.id == "3").unwrap();
    assert_eq!(oval.node_type, PptxNodeType::Shape);
    assert_eq!(oval.preset.as_deref(), Some("ellipse"));
    assert!(oval.path.as_deref().unwrap().starts_with('M'));
    assert!(matches!(
        oval.fill,
        Some(PptxFill::Solid { ref color }) if color == "#4472C4"
    ));
    let oval_stroke = oval.stroke.as_ref().expect("lnRef should produce stroke");
    assert_eq!(oval_stroke.color, "#4472C4");
    assert_eq!(oval_stroke.width_emu, 12_700.0);
    let oval_text = oval.text.as_ref().unwrap();
    assert_eq!(oval_text.paragraphs[0].runs[0].text, "Hello");
    assert_eq!(oval_text.paragraphs[0].runs[0].size_pt, 18.0);

    let child = slide.nodes.iter().find(|n| n.id == "5").unwrap();
    assert_eq!(
        (child.x, child.y, child.w, child.h),
        (1_000_000.0, 1_000_000.0, 200.0, 200.0)
    );
    assert_eq!(
        child.path.as_deref(),
        Some("M 0 0 L 200 0 L 200 200 L 0 200 Z")
    );
    assert!(matches!(
        child.fill,
        Some(PptxFill::Solid { ref color }) if color == "#FF0000"
    ));

    let group_fill_child = slide.nodes.iter().find(|n| n.id == "11").unwrap();
    assert!(matches!(
        group_fill_child.fill,
        Some(PptxFill::Solid { ref color }) if color == "#123456"
    ));

    let pic = slide.nodes.iter().find(|n| n.id == "6").unwrap();
    assert_eq!(pic.node_type, PptxNodeType::Picture);
    assert_eq!(pic.source_part.as_deref(), Some("ppt/media/image1.png"));
    let src = pic.src.as_ref().expect("picture media should be extracted");
    assert!(
        std::path::Path::new(src).is_file(),
        "missing extracted media: {src}"
    );
    let media_name = std::path::Path::new(src)
        .file_name()
        .expect("media filename")
        .to_string_lossy()
        .to_string();
    assert!(
        media_name.ends_with(".png"),
        "unexpected media name: {media_name}"
    );
    assert_eq!(media_name.len(), 64 + ".png".len());
    assert!(media_name[..64].chars().all(|c| c.is_ascii_hexdigit()));
    let crop = pic.crop.unwrap();
    assert!((crop.l - 0.1).abs() < 1e-9);
    assert_eq!((crop.t, crop.r, crop.b), (0.0, 0.0, 0.0));

    assert_eq!(slide.notes.as_deref(), Some("备注内容"));

    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}

#[test]
fn rejects_non_zip_and_old_ppt() {
    let dir = std::env::temp_dir();
    let base = format!(
        "quicklook-pptx-invalid-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let txt = dir.join(format!("{base}.txt"));
    std::fs::write(&txt, b"not a zip").unwrap();
    let err = read_pptx(&txt.to_string_lossy()).unwrap_err();
    assert!(matches!(err, QuickLookError::PptxParse(_)));
    let _ = std::fs::remove_file(&txt);

    let ole = dir.join(format!("{base}.ppt"));
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    let needle: Vec<u8> = "PowerPoint Document"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    bytes.extend_from_slice(&needle);
    std::fs::write(&ole, bytes).unwrap();
    let err = read_pptx(&ole.to_string_lossy()).unwrap_err();
    assert!(matches!(err, QuickLookError::PptxParse(_)));
    let _ = std::fs::remove_file(&ole);

    let enc = dir.join(format!("{base}-enc.pptx"));
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    let needle: Vec<u8> = "EncryptedPackage"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    bytes.extend_from_slice(&needle);
    std::fs::write(&enc, bytes).unwrap();
    let err = read_pptx(&enc.to_string_lossy()).unwrap_err();
    assert!(matches!(err, QuickLookError::PptxEncrypted));
    let _ = std::fs::remove_file(&enc);
}

#[test]
fn keeps_placeholder_when_one_slide_fails_to_parse() {
    let pres = format!(
        r#"<p:presentation xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}">
             <p:sldIdLst>
               <p:sldId id="256" r:id="rId1"/>
               <p:sldId id="257" r:id="rId3"/>
             </p:sldIdLst>
             <p:sldSz cx="9144000" cy="6858000"/>
           </p:presentation>"#
    );
    let pres_rels = format!(
        r#"<Relationships xmlns="{NS_REL}">
             <Relationship Id="rId1" Type="{REL_BASE}/slide" Target="slides/slide1.xml"/>
             <Relationship Id="rId2" Type="{REL_BASE}/theme" Target="theme/theme1.xml"/>
             <Relationship Id="rId3" Type="{REL_BASE}/slide" Target="slides/slide2.xml"/>
           </Relationships>"#
    );
    let files: Vec<(String, Vec<u8>)> = vec![
        ("_rels/.rels".to_string(), root_rels().into_bytes()),
        ("ppt/presentation.xml".to_string(), pres.into_bytes()),
        (
            "ppt/_rels/presentation.xml.rels".to_string(),
            pres_rels.into_bytes(),
        ),
        ("ppt/theme/theme1.xml".to_string(), theme_xml().into_bytes()),
        (
            "ppt/slides/slide1.xml".to_string(),
            slide_xml().into_bytes(),
        ),
        (
            "ppt/slides/_rels/slide1.xml.rels".to_string(),
            slide_rels().into_bytes(),
        ),
        (
            "ppt/slideLayouts/slideLayout1.xml".to_string(),
            layout_xml().into_bytes(),
        ),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_string(),
            layout_rels().into_bytes(),
        ),
        (
            "ppt/slideMasters/slideMaster1.xml".to_string(),
            master_xml().into_bytes(),
        ),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".to_string(),
            master_rels().into_bytes(),
        ),
        (
            "ppt/notesSlides/notesSlide1.xml".to_string(),
            notes_xml().into_bytes(),
        ),
        (
            "ppt/slides/slide2.xml".to_string(),
            b"<p:sld>not valid xml".to_vec(),
        ),
    ];

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, bytes) in files {
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    let path = std::env::temp_dir().join(format!(
        "quicklook-pptx-two-slides-{}-{}.pptx",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, bytes).unwrap();

    let deck = read_pptx(&path.to_string_lossy()).unwrap();
    assert_eq!(deck.slides.len(), 2);
    assert!(!deck.slides[0].nodes.is_empty());
    assert_eq!(deck.slides[1].index, 1);
    assert!(deck.slides[1].nodes.is_empty());
    assert!(deck.warnings.iter().any(|w| w.contains("第 2 页")));

    let _ = std::fs::remove_file(&path);
}

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&4u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

#[test]
fn applies_table_styles_conditions_merges_and_local_overrides() {
    let table_styles = format!(
        r#"<a:tblStyleLst xmlns:a="{NS_A}" def="{{DEF}}">
  <a:tblStyle styleId="{{DEF}}" styleName="Test">
    <a:tblBg><a:fillRef idx="1"><a:schemeClr val="accent2"/></a:fillRef></a:tblBg>
    <a:wholeTbl>
      <a:tcTxStyle><a:fontRef idx="minor"><a:schemeClr val="tx1"/></a:fontRef><a:schemeClr val="tx1"/></a:tcTxStyle>
      <a:tcStyle>
        <a:tcBdr>
          <a:left><a:ln w="12700"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:left>
          <a:right><a:ln w="12700"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:right>
          <a:top><a:ln w="12700"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:top>
          <a:bottom><a:ln w="12700"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:bottom>
          <a:insideH><a:ln w="12700"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:insideH>
          <a:insideV><a:ln w="12700"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:insideV>
        </a:tcBdr>
        <a:fill><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:fill>
      </a:tcStyle>
    </a:wholeTbl>
    <a:band1H>
      <a:tcStyle>
        <a:fill><a:solidFill><a:schemeClr val="accent1"><a:tint val="40000"/></a:schemeClr></a:solidFill></a:fill>
      </a:tcStyle>
    </a:band1H>
    <a:firstRow>
      <a:tcTxStyle b="on" i="on"><a:schemeClr val="lt1"/></a:tcTxStyle>
      <a:tcStyle>
        <a:tcBdr>
          <a:bottom><a:ln w="38100"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln></a:bottom>
        </a:tcBdr>
        <a:fill><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:fill>
      </a:tcStyle>
    </a:firstRow>
  </a:tblStyle>
</a:tblStyleLst>"#
    );
    let pres_rels = presentation_rels().replace(
        "</Relationships>",
        &format!(
            r#"  <Relationship Id="rId3" Type="{REL_BASE}/tableStyles" Target="tableStyles.xml"/>
</Relationships>"#
        ),
    );
    let cell = |text: &str, tc_pr: &str| {
        format!(
            r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></a:txBody><a:tcPr>{tc_pr}</a:tcPr></a:tc>"#
        )
    };
    let table_xml = format!(
        r#"      <p:graphicFrame>
        <p:nvGraphicFramePr><p:cNvPr id="30" name="Table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>
        <p:xfrm><a:off x="100000" y="200000"/><a:ext cx="900000" cy="600000"/></p:xfrm>
        <a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">
          <a:tbl>
            <a:tblPr firstRow="1" bandRow="1"><a:tableStyleId>{{DEF}}</a:tableStyleId></a:tblPr>
            <a:tblGrid><a:gridCol w="300000"/><a:gridCol w="300000"/><a:gridCol w="300000"/></a:tblGrid>
            <a:tr h="200000">
              <a:tc gridSpan="2"><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Header</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>
              <a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>V</a:t></a:r></a:p></a:txBody><a:tcPr vert="vert270"><a:lnB w="6350"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:lnB><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:tcPr></a:tc>
            </a:tr>
            <a:tr h="200000">
              {c1}
              {c2}
              <a:tc rowSpan="2"><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Span</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>
            </a:tr>
            <a:tr h="200000">
              {c3}
              {c4}
              <a:tc vMerge="1"/>
            </a:tr>
          </a:tbl>
        </a:graphicData></a:graphic>
      </p:graphicFrame>
"#,
        c1 = cell("B1", ""),
        c2 = cell("B2", ""),
        c3 = cell("R3", ""),
        c4 = cell("BG", "<a:noFill/>"),
    );
    let slide = slide_xml().replace("</p:spTree>", &format!("{table_xml}    </p:spTree>"));
    let path = fixture_with_overrides(
        "table-style",
        &[
            ("ppt/_rels/presentation.xml.rels", pres_rels.into_bytes()),
            ("ppt/tableStyles.xml", table_styles.into_bytes()),
            ("ppt/slides/slide1.xml", slide.into_bytes()),
        ],
    );
    let deck = read_pptx(&path).expect("table style fixture");
    let nodes = &deck.slides[0].nodes;
    let find = |id: &str| {
        nodes
            .iter()
            .find(|n| n.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };

    let header = find("30-r0c0");
    assert_eq!((header.w, header.h), (600_000.0, 200_000.0));
    assert!(matches!(
        header.fill,
        Some(PptxFill::Solid { ref color }) if color == "#4472C4"
    ));
    let header_run = &header.text.as_ref().unwrap().paragraphs[0].runs[0];
    assert!(header_run.bold);
    assert!(header_run.italic);
    assert_eq!(header_run.color, "#FFFFFF");
    assert_eq!(header_run.font_family.as_deref(), Some("Calibri"));

    let local = find("30-r0c2");
    assert!(matches!(
        local.fill,
        Some(PptxFill::Solid { ref color }) if color == "#00FF00"
    ));
    let borders = local.borders.as_ref().expect("local borders");
    assert_eq!(
        borders
            .top
            .as_ref()
            .map(|s| (s.color.as_str(), s.width_emu)),
        Some(("#4472C4", 12_700.0))
    );
    assert_eq!(
        borders
            .bottom
            .as_ref()
            .map(|s| (s.color.as_str(), s.width_emu)),
        Some(("#FF0000", 6_350.0))
    );
    assert_eq!(
        borders.left.as_ref().map(|s| s.color.as_str()),
        Some("#4472C4")
    );
    assert_eq!(
        borders.right.as_ref().map(|s| s.color.as_str()),
        Some("#4472C4")
    );
    assert_eq!(
        local.text.as_ref().unwrap().vertical,
        Some(PptxTextVertical::Vert270)
    );

    let band = find("30-r1c0");
    assert!(matches!(
        band.fill,
        Some(PptxFill::Solid { ref color }) if color == "#8FAADC"
    ));
    let band_run = &band.text.as_ref().unwrap().paragraphs[0].runs[0];
    assert!(!band_run.bold);
    assert_eq!(band_run.color, "#000000");

    let span = find("30-r1c2");
    assert_eq!(span.h, 400_000.0);
    assert!(nodes.iter().all(|n| n.id != "30-r2c2"));

    let plain = find("30-r2c0");
    assert!(matches!(
        plain.fill,
        Some(PptxFill::Solid { ref color }) if color == "#FFFFFF"
    ));

    let bg_cell = find("30-r2c1");
    assert!(matches!(
        bg_cell.fill,
        Some(PptxFill::Solid { ref color }) if color == "#ED7D31"
    ));

    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}

#[test]
fn parses_picture_crop_stretch_tile_effects_and_shape_blip_fill() {
    let slide = slide_xml().replace(
        "</p:spTree>",
        r#"      <p:pic>
        <p:nvPicPr><p:cNvPr id="40" name="Effects"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>
        <p:blipFill>
          <a:blip r:embed="rId2">
            <a:alphaModFix amt="50000"/>
            <a:grayscl/>
            <a:lum bright="-20000" contrast="30000"/>
          </a:blip>
          <a:srcRect l="5000" t="10000" r="5000" b="10000"/>
          <a:stretch><a:fillRect l="10000" t="20000" r="10000" b="20000"/></a:stretch>
        </p:blipFill>
        <p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="400000" cy="200000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>
      </p:pic>
      <p:pic>
        <p:nvPicPr><p:cNvPr id="41" name="Tiled"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>
        <p:blipFill>
          <a:blip r:embed="rId4"><a:biLevel thresh="30000"/></a:blip>
          <a:tile tx="1mm" ty="2pt" sx="50000" sy="150000" flip="xy" algn="ctr"/>
        </p:blipFill>
        <p:spPr><a:xfrm><a:off x="0" y="300000"/><a:ext cx="400000" cy="200000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>
      </p:pic>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="42" name="ImageFill"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="0" y="600000"/><a:ext cx="300000" cy="150000"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
          <a:blipFill>
            <a:blip r:embed="rId4"><a:alphaModFix amt="80000"/></a:blip>
            <a:tile tx="0" ty="0" sx="100000" sy="100000"/>
          </a:blipFill>
        </p:spPr>
      </p:sp>
    </p:spTree>"#,
    );
    let rels = slide_rels().replace(
        "</Relationships>",
        &format!(
            r#"  <Relationship Id="rId4" Type="{REL_BASE}/image" Target="../media/tile.png"/>
</Relationships>"#
        ),
    );
    let path = fixture_with_overrides(
        "image-effects",
        &[
            ("ppt/slides/slide1.xml", slide.into_bytes()),
            ("ppt/slides/_rels/slide1.xml.rels", rels.into_bytes()),
            ("ppt/media/tile.png", png_header(40, 20)),
        ],
    );
    let deck = read_pptx(&path).expect("image effects fixture");
    let nodes = &deck.slides[0].nodes;
    let find = |id: &str| {
        nodes
            .iter()
            .find(|n| n.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };

    let pic = find("40");
    let crop = pic.crop.expect("crop");
    assert!((crop.l - 0.05).abs() < 1e-9);
    assert!((crop.t - 0.1).abs() < 1e-9);
    assert!((crop.r - 0.05).abs() < 1e-9);
    assert!((crop.b - 0.1).abs() < 1e-9);
    let stretch = pic.stretch.expect("stretch");
    assert!((stretch.l - 0.1).abs() < 1e-9);
    assert!((stretch.t - 0.2).abs() < 1e-9);
    assert!((stretch.r - 0.1).abs() < 1e-9);
    assert!((stretch.b - 0.2).abs() < 1e-9);
    let effects = pic.blip_effects.expect("blip effects");
    assert!((effects.alpha.unwrap() - 0.5).abs() < 1e-9);
    assert_eq!(effects.grayscale, Some(true));
    assert!((effects.lum_bright.unwrap() + 0.2).abs() < 1e-9);
    assert!((effects.lum_contrast.unwrap() - 0.3).abs() < 1e-9);

    let tiled = find("41");
    let tile = tiled.tile.as_ref().expect("tile");
    assert!((tile.tx - 36_000.0).abs() < 1e-6);
    assert!((tile.ty - 25_400.0).abs() < 1e-6);
    assert!((tile.sx - 0.5).abs() < 1e-9);
    assert!((tile.sy - 1.5).abs() < 1e-9);
    assert_eq!(tile.flip.as_deref(), Some("xy"));
    assert_eq!(tile.algn.as_deref(), Some("ctr"));
    let size = tiled.image_size.expect("intrinsic png size");
    assert_eq!((size.w_px, size.h_px), (40.0, 20.0));
    let threshold = tiled.blip_effects.expect("biLevel").bi_level.unwrap();
    assert!((threshold - 0.3).abs() < 1e-9);
    assert_eq!(tiled.source_part.as_deref(), Some("ppt/media/tile.png"));

    let shape = find("42");
    let Some(PptxFill::Blip {
        source_part,
        tile: fill_tile,
        effects: fill_effects,
        image_size,
        ..
    }) = shape.fill.as_ref()
    else {
        panic!("shape should have blip fill");
    };
    assert_eq!(source_part, "ppt/media/tile.png");
    assert!(fill_tile.is_some());
    assert_eq!(image_size.map(|s| (s.w_px, s.h_px)), Some((40.0, 20.0)));
    assert_eq!(
        fill_effects
            .as_ref()
            .and_then(|e| e.alpha.map(|a| (a * 10.0).round())),
        Some(8.0)
    );

    let _ = std::fs::remove_file(&path);
    let _ = clear_pptx_cache();
}
