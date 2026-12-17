// BlueprintGeneratedClass BP_SubSonic_Stupefy.BP_SubSonic_Stupefy_C
// Size: 0x584 (Inherited: 0x538)
struct ABP_SubSonic_Stupefy_C : AMunitionType_SubsonicSpell {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x538(0x08)
	struct UNiagaraComponent* Splibbds; // 0x540(0x08)
	float ScaleValue; // 0x548(0x04)
	char pad_54C[0x4]; // 0x54c(0x04)
	struct FTransform FieldTransform; // 0x550(0x30)
	float FieldRadius; // 0x580(0x04)

	void OnHit(struct FHitResult& HitResult, bool bDestroyed, bool bHit, bool bBlocked, bool bFailed); // Function BP_SubSonic_Stupefy.BP_SubSonic_Stupefy_C.OnHit // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveBeginPlay(); // Function BP_SubSonic_Stupefy.BP_SubSonic_Stupefy_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_SubSonic_Stupefy(int32_t EntryPoint); // Function BP_SubSonic_Stupefy.BP_SubSonic_Stupefy_C.ExecuteUbergraph_BP_SubSonic_Stupefy // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

