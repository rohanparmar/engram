use engram_hub::corrections::CorrectionProjector;
use engram_projection_engine::PostgresCorrectionProjector;

#[test]
fn postgres_correction_adapter_implements_the_receive_only_projector_seam() {
    fn assert_projector<T: CorrectionProjector>() {}

    assert_projector::<PostgresCorrectionProjector>();
}
