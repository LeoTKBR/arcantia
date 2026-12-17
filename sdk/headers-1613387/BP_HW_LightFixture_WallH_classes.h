// BlueprintGeneratedClass BP_HW_LightFixture_WallH.BP_HW_LightFixture_WallH_C
// Size: 0xaa8 (Inherited: 0xa8c)
struct ABP_HW_LightFixture_WallH_C : ABP_LightFixture_Master_C {
	char pad_A8C[0x4]; // 0xa8c(0x04)
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xa90(0x08)
	struct UPointLightComponent* Point Light_0; // 0xa98(0x08)
	struct USpotLightComponent* Spot Light_0; // 0xaa0(0x08)

	void ReceiveBeginPlay(); // Function BP_HW_LightFixture_WallH.BP_HW_LightFixture_WallH_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_HW_LightFixture_WallH(int32_t EntryPoint); // Function BP_HW_LightFixture_WallH.BP_HW_LightFixture_WallH_C.ExecuteUbergraph_BP_HW_LightFixture_WallH // (Final|UbergraphFunction) // @ game+0x3c2e300
};

