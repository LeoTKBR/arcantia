// BlueprintGeneratedClass BP_HM_LightPost_C.BP_HM_LightPost_C_C
// Size: 0xaa0 (Inherited: 0xa8c)
struct ABP_HM_LightPost_C_C : ABP_LightFixture_Master_C {
	char pad_A8C[0x4]; // 0xa8c(0x04)
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xa90(0x08)
	struct ABP_Candles_C* LanternVar; // 0xa98(0x08)

	void ReceiveBeginPlay(); // Function BP_HM_LightPost_C.BP_HM_LightPost_C_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_HM_LightPost_C(int32_t EntryPoint); // Function BP_HM_LightPost_C.BP_HM_LightPost_C_C.ExecuteUbergraph_BP_HM_LightPost_C // (Final|UbergraphFunction) // @ game+0x3c2e300
};

