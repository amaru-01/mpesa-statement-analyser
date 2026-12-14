//! Builds a tiny text-only PDF from lines of text, optionally password-locked (RC4 128-bit).
use lopdf::content::{Content, Operation};
use lopdf::encryption::Permissions;
use lopdf::{Dictionary, Document, EncryptionState, EncryptionVersion, Object, Stream, dictionary};

pub fn build_pdf(text: &str, password: Option<&str>) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier",
    });
    let resources_id = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font_id } });

    let mut page_ids = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for chunk in lines.chunks(40) {
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 8.into()]),
            Operation::new("TL", vec![10.into()]),
            Operation::new("Td", vec![10.into(), 780.into()]),
        ];
        for l in chunk {
            ops.push(Operation::new("Tj", vec![Object::string_literal(*l)]));
            ops.push(Operation::new("T*", vec![]));
        }
        ops.push(Operation::new("ET", vec![]));
        let content = Content { operations: ops }.encode().unwrap();
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content));
        page_ids.push(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => resources_id,
        }));
    }
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids.iter().map(|i| Object::Reference(*i)).collect::<Vec<_>>(),
            "Count" => page_ids.len() as i64,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    // Encryption needs a file ID in the trailer.
    doc.trailer.set(
        "ID",
        vec![
            Object::string_literal("synthetic-id-0001"),
            Object::string_literal("synthetic-id-0001"),
        ],
    );

    if let Some(pw) = password {
        let version = EncryptionVersion::V2 {
            document: &doc,
            owner_password: "owner-secret-for-tests",
            user_password: pw,
            key_length: 128,
            permissions: Permissions::all(),
        };
        let state = EncryptionState::try_from(version).unwrap();
        doc.encrypt(&state).unwrap();
    }
    let mut buf = Vec::new();
    doc.save_to(&mut buf).unwrap();
    buf
}
