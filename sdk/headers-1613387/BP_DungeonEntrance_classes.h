// BlueprintGeneratedClass BP_DungeonEntrance.BP_DungeonEntrance_C
// Size: 0x430 (Inherited: 0x260)
struct ABP_DungeonEntrance_C : ADungeonEntrancePlacement {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x260(0x08)
	struct UChildActorComponent* BP_DungeonLOC_Marker; // 0x268(0x08)
	struct USceneComponent* DungeonLocation; // 0x270(0x08)
	struct UBoxComponent* EntranceBlocker; // 0x278(0x08)
	struct USphereComponent* Sphere; // 0x280(0x08)
	struct UChildActorComponent* InteractChildActor; // 0x288(0x08)
	struct USceneComponent* SwimmingTransform; // 0x290(0x08)
	struct USceneComponent* CairnATransform; // 0x298(0x08)
	struct USceneComponent* SanctumTransform; // 0x2a0(0x08)
	struct UChildActorComponent* Parent; // 0x2a8(0x08)
	struct UTargetComponent* Target; // 0x2b0(0x08)
	struct USceneComponent* DefaultSceneRoot; // 0x2b8(0x08)
	struct UChildActorComponent* NewVar_2; // 0x2c0(0x08)
	struct FString PlayerStartTag; // 0x2c8(0x10)
	struct TMap<enum class E_AVA_DungeonType, struct TSoftClassPtr<AActor>> DungeonTypeToMesh; // 0x2d8(0x50)
	enum class E_DungeonEntranceLockTypes LockType; // 0x328(0x01)
	char pad_329[0x7]; // 0x329(0x07)
	struct TSoftObjectPtr<UWorld> WorldToLoad; // 0x330(0x28)
	struct ABP_DungeonInteract_C* InteractActor; // 0x358(0x08)
	bool SwitchActive; // 0x360(0x01)
	bool EnableAudio; // 0x361(0x01)
	char pad_362[0x6]; // 0x362(0x06)
	struct FString BeaconText; // 0x368(0x10)
	struct FSTR_TransientDungeonListData EntranceData; // 0x378(0xb8)

	void GetDungeonDatatableHandle(struct FDataTableRowHandle& DungeonNameList); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.GetDungeonDatatableHandle // (Public|HasOutParms|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	struct FName GetUniqueBeaconId(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.GetUniqueBeaconId // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void GetDungeonTypeFromName(struct FName DungeonTypeName, enum class E_AVA_DungeonType& DungeonType); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.GetDungeonTypeFromName // (Public|HasOutParms|BlueprintCallable|BlueprintEvent|BlueprintPure) // @ game+0x3c2e300
	void DayNightCheck(bool& CheckPassed); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.DayNightCheck // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void SetLockState(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.SetLockState // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void MissionStateCheck(bool& MissionCheckPassed); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.MissionStateCheck // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void LockCheck(bool& LockPassed); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.LockCheck // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void StatCheck(bool& Load); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.StatCheck // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void UserConstructionScript(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.UserConstructionScript // (Event|Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveTick(float DeltaSeconds); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.ReceiveTick // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveBeginPlay(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void BP_IFACE_Sanctum_Dungeon_1_Healed(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.BP_IFACE_Sanctum_Dungeon_1_Healed // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void UpdateInteractCheck(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.UpdateInteractCheck // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__Sphere_K2Node_ComponentBoundEvent_0_ComponentBeginOverlapSignature__DelegateSignature(struct UPrimitiveComponent* OverlappedComponent, struct AActor* OtherActor, struct UPrimitiveComponent* OtherComp, int32_t OtherBodyIndex, bool bFromSweep, struct FHitResult& SweepResult); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.BndEvt__Sphere_K2Node_ComponentBoundEvent_0_ComponentBeginOverlapSignature__DelegateSignature // (HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void BP_IFACE_Sanctum_Dungeon_1_Destroyed(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.BP_IFACE_Sanctum_Dungeon_1_Destroyed // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void SwitchOn(struct AActor* SwitchActor); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.SwitchOn // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void AudioCheck(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.AudioCheck // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void BP_IFACE_Santum_Dungeon_Entrance_START(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.BP_IFACE_Santum_Dungeon_Entrance_START // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void SwitchOff(struct AActor* SwitchActor); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.SwitchOff // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void DungeonLocsInteractUpdate(struct UObject* Caller); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.DungeonLocsInteractUpdate // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void BP_IFACE_Santum_Dungeon_Entrance_END(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.BP_IFACE_Santum_Dungeon_Entrance_END // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void RegisterDungeon(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.RegisterDungeon // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteLevelLoad(); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.ExecuteLevelLoad // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_DungeonEntrance(int32_t EntryPoint); // Function BP_DungeonEntrance.BP_DungeonEntrance_C.ExecuteUbergraph_BP_DungeonEntrance // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

