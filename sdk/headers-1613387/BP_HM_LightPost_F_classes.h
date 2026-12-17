// BlueprintGeneratedClass BP_HM_LightPost_F.BP_HM_LightPost_F_C
// Size: 0xaa8 (Inherited: 0xa8c)
struct ABP_HM_LightPost_F_C : ABP_LightFixture_Master_C {
	char pad_A8C[0x4]; // 0xa8c(0x04)
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xa90(0x08)
	struct UNiagaraComponent* Niagara; // 0xa98(0x08)
	struct ABP_Candles_C* LanternVar; // 0xaa0(0x08)

	void ReceiveBeginPlay(); // Function BP_HM_LightPost_F.BP_HM_LightPost_F_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_HM_LightPost_F(int32_t EntryPoint); // Function BP_HM_LightPost_F.BP_HM_LightPost_F_C.ExecuteUbergraph_BP_HM_LightPost_F // (Final|UbergraphFunction) // @ game+0x3c2e300
};

