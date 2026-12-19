use rust_decimal::Decimal;

/// Inputs for the fixed contract template. Every figure is copied from the
/// deterministic domain result; the LLM may add narration but never numbers.
#[derive(Debug, Clone)]
pub struct ContractData {
    pub contract_no: String,
    pub version: u32,
    pub seller_name: String,
    pub buyer_name: String,
    pub commodity_name: String,
    pub qty_kg: Decimal,
    pub price_per_kg: Decimal,
    pub total_idr: Decimal,
    pub escrow_idr: Decimal,
    pub origin: String,
    pub dest: String,
    pub eta: String,
}

pub fn draft_contract(d: &ContractData) -> String {
    format!(
        "# Kontrak Pengiriman Muatan Segar\n\n\
         Nomor: {no} · versi {version}\n\n\
         Penjual: {seller}\n\nPembeli: {buyer}\n\n\
         ## Muatan\n\n\
         - Komoditas: {commodity}\n\
         - Volume: {qty:.2} kg\n\
         - Harga: Rp {price:.2}/kg\n\
         - Nilai transaksi: Rp {total:.2}\n\
         - Escrow: Rp {escrow:.2}\n\
         - Rute: {origin} → {dest}\n\
         - Perkiraan tiba: {eta}\n\n\
         ## Ketentuan\n\n\
         Harga, susut, umur simpan, dan nilai escrow dihitung oleh domain Rust. \
         Pembeli menerima mutu sesuai faktor mutu pada saat tiba. Pembayaran uang muka \
         ditahan escrow sampai serah terima dikonfirmasi.\n",
        no = d.contract_no,
        version = d.version,
        seller = d.seller_name,
        buyer = d.buyer_name,
        commodity = d.commodity_name,
        qty = d.qty_kg,
        price = d.price_per_kg,
        total = d.total_idr,
        escrow = d.escrow_idr,
        origin = d.origin,
        dest = d.dest,
        eta = d.eta,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn sample() -> ContractData {
        ContractData {
            contract_no: "ACO-0012-SUB-v1".into(),
            version: 1,
            seller_name: "Koperasi Brebes".into(),
            buyer_name: "PT Pasar Segar".into(),
            commodity_name: "Cabai rawit merah".into(),
            qty_kg: dec!(2000),
            price_per_kg: dec!(66662),
            total_idr: dec!(119117628),
            escrow_idr: dec!(595588.14),
            origin: "Brebes".into(),
            dest: "Surabaya".into(),
            eta: "2026-12-09T08:00:00Z".into(),
        }
    }

    #[test]
    fn template_carries_every_deterministic_figure() {
        let md = draft_contract(&sample());
        assert!(md.contains("ACO-0012-SUB-v1"));
        assert!(md.contains("versi 1"));
        assert!(md.contains("2000.00 kg"));
        assert!(md.contains("Rp 66662.00/kg"));
        assert!(md.contains("Rp 119117628.00"));
        assert!(md.contains("Rp 595588.14"));
        assert!(md.contains("Brebes → Surabaya"));
    }
}
