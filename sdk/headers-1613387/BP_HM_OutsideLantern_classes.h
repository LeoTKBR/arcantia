// BlueprintGeneratedClass BP_HM_OutsideLantern.BP_HM_OutsideLantern_C
// Size: 0xad4 (Inherited: 0xa8c)
struct ABP_HM_OutsideLantern_C : ABP_LightFixture_Master_C {
	char pad_A8C[0x4]; // 0xa8c(0x04)
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xa90(0x08)
	float Timeline_0_NewTrack_0_38A80C184B17A18882C753A4D21E2776; // 0xa98(0x04)
	enum class ETimelineDirection Timeline_0__Direction_38A80C184B17A18882C753A4D21E2776; // 0xa9c(0x01)
	char pad_A9D[0x3]; // 0xa9d(0x03)
	struct UTimelineComponent* Timeline_0; // 0xaa0(0x08)
	struct UPointLightComponent* Point Light_0; // 0xaa8(0x08)
	struct USpotLightComponent* Spot Light_0; // 0xab0(0x08)
	float Delay; // 0xab8(0x04)
	char pad_ABC[0x4]; // 0xabc(0x04)
	struct TArray<float> Intensities; // 0xac0(0x10)
	float TargetIntinsity; // 0xad0(0x04)

	void Timeline_0__FinishedFunc(); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.Timeline_0__FinishedFunc // (BlueprintEvent) // @ game+0x3c2e300
	void Timeline_0__UpdateFunc(); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.Timeline_0__UpdateFunc // (BlueprintEvent) // @ game+0x3c2e300
	void ReceiveBeginPlay(); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void SwitchOn(struct AActor* SwitchActor); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.SwitchOn // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void SwitchOff(struct AActor* SwitchActor); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.SwitchOff // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void Brighten(); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.Brighten // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_HM_OutsideLantern(int32_t EntryPoint); // Function BP_HM_OutsideLantern.BP_HM_OutsideLantern_C.ExecuteUbergraph_BP_HM_OutsideLantern // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

