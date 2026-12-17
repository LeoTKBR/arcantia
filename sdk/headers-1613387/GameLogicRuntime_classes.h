// Class GameLogicRuntime.GameLogicBPFunctionLibrary
// Size: 0x28 (Inherited: 0x28)
struct UGameLogicBPFunctionLibrary : UBlueprintFunctionLibrary {

	struct UGameLogicObject* SpawnAndAttachToGameLogicObject(struct UObject* InBlueprint); // Function GameLogicRuntime.GameLogicBPFunctionLibrary.SpawnAndAttachToGameLogicObject // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cef70
	void DetachFromGameLogicEvents(struct UObject* InputReceiver, struct UGameLogicObject* GameLogicObject); // Function GameLogicRuntime.GameLogicBPFunctionLibrary.DetachFromGameLogicEvents // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb430
	void AttachToGameLogicEvents(struct UObject* InputReceiver, struct UGameLogicObject* GameLogicObject); // Function GameLogicRuntime.GameLogicBPFunctionLibrary.AttachToGameLogicEvents // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cab30
};

// Class GameLogicRuntime.GameLogicBase
// Size: 0x28 (Inherited: 0x28)
struct UGameLogicBase : UObject {
};

// Class GameLogicRuntime.GameLogicBoolBase
// Size: 0x40 (Inherited: 0x28)
struct UGameLogicBoolBase : UGameLogicBase {
	char pad_28[0x18]; // 0x28(0x18)

	bool GetCachedValue(); // Function GameLogicRuntime.GameLogicBoolBase.GetCachedValue // (Native|Public|BlueprintCallable) // @ game+0x17a2bd0
};

// Class GameLogicRuntime.GameLogicBoolResultDelegateBinding
// Size: 0x38 (Inherited: 0x28)
struct UGameLogicBoolResultDelegateBinding : UDynamicBlueprintBinding {
	struct TArray<struct FGameLogicBlueprintActionDelegateBinding> ActionDelegateBindings; // 0x28(0x10)
};

// Class GameLogicRuntime.GameLogicComponent
// Size: 0xd8 (Inherited: 0xd0)
struct UGameLogicComponent : UActorComponent {
	struct UGameLogicObject* GameLogicObject; // 0xd0(0x08)

	void SetInt32Variable_OnActor(struct AActor* InActor, struct FName_GameLogicVarInt32 Int32VarName, int32_t Value); // Function GameLogicRuntime.GameLogicComponent.SetInt32Variable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cea80
	void SetInt32Variable(struct FName_GameLogicVarInt32 Int32VarName, int32_t Value); // Function GameLogicRuntime.GameLogicComponent.SetInt32Variable // (Native|Public|BlueprintCallable) // @ game+0x60ce8e0
	void SetFloatVariable_OnActor(struct AActor* InActor, struct FName_GameLogicVarFloat FloatVarName, float Value); // Function GameLogicRuntime.GameLogicComponent.SetFloatVariable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ce7e0
	void SetFloatVariable(struct FName_GameLogicVarFloat FloatVarName, float Value); // Function GameLogicRuntime.GameLogicComponent.SetFloatVariable // (Native|Public|BlueprintCallable) // @ game+0x60ce640
	void SetBoolVariable_OnActor(struct AActor* InActor, struct FName_GameLogicVarBool BoolVarName, bool bValue); // Function GameLogicRuntime.GameLogicComponent.SetBoolVariable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ce1a0
	void SetBoolVariable(struct FName_GameLogicVarBool BoolVarName, bool bValue); // Function GameLogicRuntime.GameLogicComponent.SetBoolVariable // (Native|Public|BlueprintCallable) // @ game+0x60ce000
	void IncrementInt32Variable_OnActor(struct AActor* InActor, struct FName_GameLogicVarInt32 Int32VarName, int32_t Delta); // Function GameLogicRuntime.GameLogicComponent.IncrementInt32Variable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cd860
	void IncrementInt32Variable(struct FName_GameLogicVarInt32 Int32VarName, int32_t Delta); // Function GameLogicRuntime.GameLogicComponent.IncrementInt32Variable // (Native|Public|BlueprintCallable) // @ game+0x60cd6c0
	struct UGameLogicVar_Int32* GetReferenceToInt32Variable_OnActor(struct AActor* InActor, struct FName_GameLogicVarInt32 Int32VarName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToInt32Variable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ccf70
	struct UGameLogicVar_Int32* GetReferenceToInt32Variable(struct FName_GameLogicVarInt32 Int32VarName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToInt32Variable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cce30
	struct UGameLogicVar_Float* GetReferenceToFloatVariable_OnActor(struct AActor* InActor, struct FName_GameLogicVarFloat FloatVarName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToFloatVariable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ccd60
	struct UGameLogicVar_Float* GetReferenceToFloatVariable(struct FName_GameLogicVarFloat FloatVarName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToFloatVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60ccc20
	struct UGameLogicExpression* GetReferenceToExpression_OnActor(struct AActor* InActor, struct FName_GameLogicExpression ExpressionName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToExpression_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ccb50
	struct UGameLogicExpression* GetReferenceToExpression(struct FName_GameLogicExpression ExpressionName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToExpression // (Final|Native|Public|BlueprintCallable) // @ game+0x60cca10
	struct UGameLogicVar_Bool* GetReferenceToBoolVariable_OnActor(struct AActor* InActor, struct FName_GameLogicVarBool BoolVarName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToBoolVariable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cc8a0
	struct UGameLogicVar_Bool* GetReferenceToBoolVariable(struct FName_GameLogicVarBool BoolVarName); // Function GameLogicRuntime.GameLogicComponent.GetReferenceToBoolVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cc760
	int32_t GetInt32Variable_OnActor(struct AActor* InActor, struct FName_GameLogicVarInt32 Int32VarName); // Function GameLogicRuntime.GameLogicComponent.GetInt32Variable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cc5f0
	int32_t GetInt32Variable(struct FName_GameLogicVarInt32 Int32VarName); // Function GameLogicRuntime.GameLogicComponent.GetInt32Variable // (Native|Public|BlueprintCallable) // @ game+0x60cc4b0
	struct UGameLogicObject* GetGameLogicObject(); // Function GameLogicRuntime.GameLogicComponent.GetGameLogicObject // (Final|Native|Public|BlueprintCallable) // @ game+0x60cc250
	float GetFloatVariable_OnActor(struct AActor* InActor, struct FName_GameLogicVarFloat FloatVarName); // Function GameLogicRuntime.GameLogicComponent.GetFloatVariable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cc180
	float GetFloatVariable(struct FName_GameLogicVarFloat FloatVarName); // Function GameLogicRuntime.GameLogicComponent.GetFloatVariable // (Native|Public|BlueprintCallable) // @ game+0x60cc040
	bool GetExpression_OnActor(struct AActor* InActor, struct FName_GameLogicExpression ExpressionName); // Function GameLogicRuntime.GameLogicComponent.GetExpression_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cbed0
	bool GetExpression(struct FName_GameLogicExpression ExpressionName); // Function GameLogicRuntime.GameLogicComponent.GetExpression // (Native|Public|BlueprintCallable) // @ game+0x60cbd90
	bool GetBoolVariable_OnActor(struct AActor* InActor, struct FName_GameLogicVarBool BoolVarName); // Function GameLogicRuntime.GameLogicComponent.GetBoolVariable_OnActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb8f0
	bool GetBoolVariable(struct FName_GameLogicVarBool BoolVarName); // Function GameLogicRuntime.GameLogicComponent.GetBoolVariable // (Native|Public|BlueprintCallable) // @ game+0x60cb7b0
};

// Class GameLogicRuntime.GameLogicExpression
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicExpression : UGameLogicSentence {

	void _MemberValueChanged(bool NewResult); // Function GameLogicRuntime.GameLogicExpression._MemberValueChanged // (Final|Native|Protected) // @ game+0x60cf260
};

// Class GameLogicRuntime.GameLogicFloatResultDelegateBinding
// Size: 0x38 (Inherited: 0x28)
struct UGameLogicFloatResultDelegateBinding : UDynamicBlueprintBinding {
	struct TArray<struct FGameLogicBlueprintActionDelegateBinding> ActionDelegateBindings; // 0x28(0x10)
};

// Class GameLogicRuntime.GameLogicGameSettings
// Size: 0x168 (Inherited: 0x38)
struct UGameLogicGameSettings : UDeveloperSettings {
	struct TArray<struct FName> Realms; // 0x38(0x10)
	struct TMap<struct FName, struct FGameLogicRealmSettings> RealmSettings; // 0x48(0x50)
	struct TArray<struct FGlobal_GameLogicVar_Bool> BoolVars; // 0x98(0x10)
	struct TArray<struct FGlobal_GameLogicVar_Int32> Int32Vars; // 0xa8(0x10)
	struct TArray<struct FGlobal_GameLogicVar_Float> FloatVars; // 0xb8(0x10)
	struct TArray<struct FGlobal_GameLogicVar_Timer> TimerVars; // 0xc8(0x10)
	struct TArray<struct FGlobal_GameLogicVar_Enum> EnumVars; // 0xd8(0x10)
	struct TArray<struct FGlobal_GameLogicVar_Bitfield> BitfieldVars; // 0xe8(0x10)
	struct TArray<struct FGlobal_GameLogicVar_String> StringVars; // 0xf8(0x10)
	struct TArray<struct FGlobal_GameLogicPropositional_Int32> PropInt32s; // 0x108(0x10)
	struct TArray<struct FGlobal_GameLogicPropositional_Float> PropFloats; // 0x118(0x10)
	struct TArray<struct FGlobal_GameLogicPropositional_Enum> PropEnums; // 0x128(0x10)
	struct TArray<struct FGlobal_GameLogicPropositional_Bitfield> PropBitfields; // 0x138(0x10)
	struct TArray<struct FGlobal_GameLogicPropositional_String> PropStrings; // 0x148(0x10)
	struct TArray<struct FGlobal_GameLogicExpression> Expressions; // 0x158(0x10)

	void SetElementSizeByPanelAndRealm(enum class EGameLogicElementSize InSize, enum class EGameLogicEditorPanel ElementType, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.SetElementSizeByPanelAndRealm // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ce2a0
	void RemoveElementByIndex(enum class EGameLogicEditorPanel ElementType, int32_t Index); // Function GameLogicRuntime.GameLogicGameSettings.RemoveElementByIndex // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cddb0
	void MoveElementByIndex(enum class EGameLogicEditorPanel ElementType, int32_t Index, int32_t IndexDelta, bool bUseRealm, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.MoveElementByIndex // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cda80
	bool IsValidElementName(struct FName& InName); // Function GameLogicRuntime.GameLogicGameSettings.IsValidElementName // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x60cd9f0
	bool IsUniqueElementName(struct FName& InName); // Function GameLogicRuntime.GameLogicGameSettings.IsUniqueElementName // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x60cd960
	int32_t GetIndexFromElement(enum class EGameLogicEditorPanel ElementType, struct FGlobal_GameLogicElement& InElement, bool bUseRealm, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.GetIndexFromElement // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x60cc280
	enum class EGameLogicElementSize GetElementSizeByPanelAndRealm(enum class EGameLogicEditorPanel ElementType, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.GetElementSizeByPanelAndRealm // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cbb80
	void GetElementNames(struct TArray<struct FName>& ElementNames); // Function GameLogicRuntime.GameLogicGameSettings.GetElementNames // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x60cbad0
	int32_t GetCountFromElement(enum class EGameLogicEditorPanel ElementType, bool bUseRealm, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.GetCountFromElement // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb9c0
	bool ElementPanelHasReferences(enum class EGameLogicEditorPanel ElementType, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.ElementPanelHasReferences // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb580
	bool ElementHasReferences(struct FName ElementName); // Function GameLogicRuntime.GameLogicGameSettings.ElementHasReferences // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb4f0
	void DestroyRealm(struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.DestroyRealm // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb3b0
	bool DestroyElementsByRealm(enum class EGameLogicEditorPanel ElementType, struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.DestroyElementsByRealm // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb250
	void CreateRealm(struct FName RealmName); // Function GameLogicRuntime.GameLogicGameSettings.CreateRealm // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb1d0
	struct FName ComputeUniqueElementName(struct FName& BaseName); // Function GameLogicRuntime.GameLogicGameSettings.ComputeUniqueElementName // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x60cb130
	struct FName AddElementToRealm(enum class EGameLogicEditorPanel ElementType, struct FName RealmName, int32_t Index, bool bCopyIndex, int32_t IndexToCopy); // Function GameLogicRuntime.GameLogicGameSettings.AddElementToRealm // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60ca7e0
};

// Class GameLogicRuntime.GameLogicInt32ResultDelegateBinding
// Size: 0x38 (Inherited: 0x28)
struct UGameLogicInt32ResultDelegateBinding : UDynamicBlueprintBinding {
	struct TArray<struct FGameLogicBlueprintActionDelegateBinding> ActionDelegateBindings; // 0x28(0x10)
};

// Class GameLogicRuntime.GameLogicMaster
// Size: 0x30 (Inherited: 0x28)
struct UGameLogicMaster : UObject {
	struct UGameLogicGameSettings* GameLogicGameSettings; // 0x28(0x08)
};

// Class GameLogicRuntime.GameLogicObject
// Size: 0x460 (Inherited: 0x28)
struct UGameLogicObject : UObject {
	struct TMap<struct FName, struct UGameLogicVar_Bool*> InstancedBoolVars; // 0x28(0x50)
	struct TMap<struct FName, struct UGameLogicVar_Int32*> InstancedInt32Vars; // 0x78(0x50)
	struct TMap<struct FName, struct UGameLogicVar_Float*> InstancedFloatVars; // 0xc8(0x50)
	struct TMap<struct FName, struct UGameLogicVar_Timer*> InstancedTimerVars; // 0x118(0x50)
	struct TMap<struct FName, struct UGameLogicVar_Enum*> InstancedEnumVars; // 0x168(0x50)
	struct TMap<struct FName, struct UGameLogicVar_Bitfield*> InstancedBitfieldVars; // 0x1b8(0x50)
	struct TMap<struct FName, struct UGameLogicVar_String*> InstancedStringVars; // 0x208(0x50)
	struct TMap<struct FName, struct UGameLogicPropositional_Int32*> InstancedPropInt32s; // 0x258(0x50)
	struct TMap<struct FName, struct UGameLogicPropositional_Float*> InstancedPropFloats; // 0x2a8(0x50)
	struct TMap<struct FName, struct UGameLogicPropositional_Enum*> InstancedPropEnums; // 0x2f8(0x50)
	struct TMap<struct FName, struct UGameLogicPropositional_Bitfield*> InstancedPropBitfields; // 0x348(0x50)
	struct TMap<struct FName, struct UGameLogicPropositional_String*> InstancedPropStrings; // 0x398(0x50)
	struct TMap<struct FName, struct UGameLogicExpression*> InstancedExpressions; // 0x3e8(0x50)
	char pad_438[0x28]; // 0x438(0x28)

	void XOrBitfieldVariable(struct FGameLogicVarAndValueBitfield VarAndValue); // Function GameLogicRuntime.GameLogicObject.XOrBitfieldVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cf0d0
	struct UGameLogicObject* SpawnGameLogicObject(struct UObject* Outer, struct UWorld* World); // Function GameLogicRuntime.GameLogicObject.SpawnGameLogicObject // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cf000
	void SetTimerVariablePauseAndValue(struct FName_GameLogicVarTimer TimerVarName, bool bFlag, float Value); // Function GameLogicRuntime.GameLogicObject.SetTimerVariablePauseAndValue // (Native|Public|BlueprintCallable) // @ game+0x60cee50
	void SetTimerVariablePause(struct FName_GameLogicVarTimer TimerVarName, bool bFlag); // Function GameLogicRuntime.GameLogicObject.SetTimerVariablePause // (Native|Public|BlueprintCallable) // @ game+0x60ced80
	void SetTimerVariable(struct FName_GameLogicVarTimer TimerVarName, float Value); // Function GameLogicRuntime.GameLogicObject.SetTimerVariable // (Native|Public|BlueprintCallable) // @ game+0x60cecb0
	void SetStringVariable(struct FName_GameLogicVarString StringVarName, struct FString Value); // Function GameLogicRuntime.GameLogicObject.SetStringVariable // (Native|Public|BlueprintCallable) // @ game+0x60ceb80
	void SetInt32Variable(struct FName_GameLogicVarInt32 Int32VarName, int32_t Value); // Function GameLogicRuntime.GameLogicObject.SetInt32Variable // (Native|Public|BlueprintCallable) // @ game+0x60ce9b0
	void SetFloatVariable(struct FName_GameLogicVarFloat FloatVarName, float Value); // Function GameLogicRuntime.GameLogicObject.SetFloatVariable // (Native|Public|BlueprintCallable) // @ game+0x60ce710
	void SetEnumVariableWithU8(struct FName_GameLogicVarEnum EnumVarName, char Value); // Function GameLogicRuntime.GameLogicObject.SetEnumVariableWithU8 // (Final|Native|Public|BlueprintCallable) // @ game+0x60ce570
	void SetEnumVariable(struct FGameLogicVarAndValueEnum VarAndValue); // Function GameLogicRuntime.GameLogicObject.SetEnumVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60ce3a0
	void SetBoolVariable(struct FName_GameLogicVarBool BoolVarName, bool bValue); // Function GameLogicRuntime.GameLogicObject.SetBoolVariable // (Native|Public|BlueprintCallable) // @ game+0x60ce0d0
	void SetBitfieldVariable(struct FGameLogicVarAndValueBitfield VarAndValue); // Function GameLogicRuntime.GameLogicObject.SetBitfieldVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cde70
	void OrBitfieldVariable(struct FGameLogicVarAndValueBitfield VarAndValue); // Function GameLogicRuntime.GameLogicObject.OrBitfieldVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cdc20
	void IncrementInt32Variable(struct FName_GameLogicVarInt32 Int32VarName, int32_t Delta); // Function GameLogicRuntime.GameLogicObject.IncrementInt32Variable // (Native|Public|BlueprintCallable) // @ game+0x60cd790
	float GetTimerVariable(struct FName_GameLogicVarTimer TimerVarName); // Function GameLogicRuntime.GameLogicObject.GetTimerVariable // (Native|Public|BlueprintCallable) // @ game+0x60cd620
	struct FString GetStringVariable(struct FName_GameLogicVarString StringVarName); // Function GameLogicRuntime.GameLogicObject.GetStringVariable // (Native|Public|BlueprintCallable) // @ game+0x60cd540
	bool GetStringPropositional(struct FName_GameLogicPropString PropName); // Function GameLogicRuntime.GameLogicObject.GetStringPropositional // (Native|Public|BlueprintCallable) // @ game+0x60cd4a0
	struct UGameLogicVar_Timer* GetReferenceToTimerVariable(struct FName_GameLogicVarTimer TimerVarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToTimerVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd400
	struct UGameLogicVar_String* GetReferenceToStringVariable(struct FName_GameLogicVarString StringVarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToStringVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd360
	struct UGameLogicPropositional_String* GetReferenceToPropString(struct FName_GameLogicPropString PropName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToPropString // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd2c0
	struct UGameLogicPropositional_Int32* GetReferenceToPropInt32(struct FName_GameLogicPropInt32 PropName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToPropInt32 // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd220
	struct UGameLogicPropositional_Float* GetReferenceToPropFloat(struct FName_GameLogicPropFloat PropName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToPropFloat // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd180
	struct UGameLogicPropositional_Enum* GetReferenceToPropEnum(struct FName_GameLogicPropEnum PropName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToPropEnum // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd0e0
	struct UGameLogicPropositional_Bitfield* GetReferenceToPropBitfield(struct FName_GameLogicPropBitfield PropName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToPropBitfield // (Final|Native|Public|BlueprintCallable) // @ game+0x60cd040
	struct UGameLogicVar_Int32* GetReferenceToInt32Variable(struct FName_GameLogicVarInt32 Int32VarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToInt32Variable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cced0
	struct UGameLogicVar_Float* GetReferenceToFloatVariable(struct FName_GameLogicVarFloat FloatVarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToFloatVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cccc0
	struct UGameLogicExpression* GetReferenceToExpression(struct FName_GameLogicExpression ExpressionName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToExpression // (Final|Native|Public|BlueprintCallable) // @ game+0x60ccab0
	struct UGameLogicVar_Enum* GetReferenceToEnumVariable(struct FName_GameLogicVarEnum EnumVarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToEnumVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cc970
	struct UGameLogicVar_Bool* GetReferenceToBoolVariable(struct FName_GameLogicVarBool BoolVarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToBoolVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cc800
	struct UGameLogicVar_Bitfield* GetReferenceToBitfieldVariable(struct FName_GameLogicVarBitfield BitfieldVarName); // Function GameLogicRuntime.GameLogicObject.GetReferenceToBitfieldVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60cc6c0
	int32_t GetInt32Variable(struct FName_GameLogicVarInt32 Int32VarName); // Function GameLogicRuntime.GameLogicObject.GetInt32Variable // (Native|Public|BlueprintCallable) // @ game+0x60cc550
	bool GetInt32Propositional(struct FName_GameLogicPropInt32 PropName); // Function GameLogicRuntime.GameLogicObject.GetInt32Propositional // (Native|Public|BlueprintCallable) // @ game+0x60cc410
	float GetFloatVariable(struct FName_GameLogicVarFloat FloatVarName); // Function GameLogicRuntime.GameLogicObject.GetFloatVariable // (Native|Public|BlueprintCallable) // @ game+0x60cc0e0
	bool GetFloatPropositional(struct FName_GameLogicPropFloat PropName); // Function GameLogicRuntime.GameLogicObject.GetFloatPropositional // (Native|Public|BlueprintCallable) // @ game+0x60cbfa0
	bool GetExpression(struct FName_GameLogicExpression ExpressionName); // Function GameLogicRuntime.GameLogicObject.GetExpression // (Native|Public|BlueprintCallable) // @ game+0x60cbe30
	char GetEnumVariable(struct FName_GameLogicVarEnum EnumVarName); // Function GameLogicRuntime.GameLogicObject.GetEnumVariable // (Native|Public|BlueprintCallable) // @ game+0x60cbcf0
	bool GetEnumPropositional(struct FName_GameLogicPropEnum PropName); // Function GameLogicRuntime.GameLogicObject.GetEnumPropositional // (Native|Public|BlueprintCallable) // @ game+0x60cbc50
	bool GetBoolVariable(struct FName_GameLogicVarBool BoolVarName); // Function GameLogicRuntime.GameLogicObject.GetBoolVariable // (Native|Public|BlueprintCallable) // @ game+0x60cb850
	struct FBitfield256 GetBitfieldVariable(struct FName_GameLogicVarBitfield BitfieldVarName); // Function GameLogicRuntime.GameLogicObject.GetBitfieldVariable // (Native|Public|BlueprintCallable) // @ game+0x60cb6f0
	bool GetBitfieldPropositional(struct FName_GameLogicPropBitfield PropName); // Function GameLogicRuntime.GameLogicObject.GetBitfieldPropositional // (Native|Public|BlueprintCallable) // @ game+0x60cb650
	struct UGameLogicObject* DestroyGameLogicObject(struct UGameLogicObject* InGameLogicObject); // Function GameLogicRuntime.GameLogicObject.DestroyGameLogicObject // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x60cb320
	void BitfieldVariable_SetBit(struct FGameLogicVarAndBitBitfield BitfieldVarName); // Function GameLogicRuntime.GameLogicObject.BitfieldVariable_SetBit // (Final|Native|Public|BlueprintCallable) // @ game+0x60cafa0
	void BitfieldVariable_SetAllBits(struct FName_GameLogicVarBitfield VarName); // Function GameLogicRuntime.GameLogicObject.BitfieldVariable_SetAllBits // (Final|Native|Public|BlueprintCallable) // @ game+0x60caf10
	void BitfieldVariable_FlipBit(struct FGameLogicVarAndBitBitfield BitfieldVarName); // Function GameLogicRuntime.GameLogicObject.BitfieldVariable_FlipBit // (Final|Native|Public|BlueprintCallable) // @ game+0x60cad80
	void BitfieldVariable_ClearBit(struct FGameLogicVarAndBitBitfield BitfieldVarName); // Function GameLogicRuntime.GameLogicObject.BitfieldVariable_ClearBit // (Final|Native|Public|BlueprintCallable) // @ game+0x60cabf0
	void AndBitfieldVariable(struct FGameLogicVarAndValueBitfield VarAndValue); // Function GameLogicRuntime.GameLogicObject.AndBitfieldVariable // (Final|Native|Public|BlueprintCallable) // @ game+0x60ca9a0
};

// Class GameLogicRuntime.GameLogicPropositional
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicPropositional : UGameLogicSentence {
};

// Class GameLogicRuntime.GameLogicPropositional_Bitfield
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicPropositional_Bitfield : UGameLogicPropositional {

	void _MemberValueChanged(struct FBitfield256 NewResult); // Function GameLogicRuntime.GameLogicPropositional_Bitfield._MemberValueChanged // (Final|Native|Protected) // @ game+0x60d68c0
};

// Class GameLogicRuntime.GameLogicPropositional_Enum
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicPropositional_Enum : UGameLogicPropositional {

	void _MemberValueChanged(char NewResult); // Function GameLogicRuntime.GameLogicPropositional_Enum._MemberValueChanged // (Final|Native|Protected) // @ game+0x60d6970
};

// Class GameLogicRuntime.GameLogicPropositional_Float
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicPropositional_Float : UGameLogicPropositional {

	void _MemberValueChanged(float NewResult); // Function GameLogicRuntime.GameLogicPropositional_Float._MemberValueChanged // (Final|Native|Protected) // @ game+0x60d6a10
};

// Class GameLogicRuntime.GameLogicPropositional_Int32
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicPropositional_Int32 : UGameLogicPropositional {

	void _MemberValueChanged(int32_t NewResult); // Function GameLogicRuntime.GameLogicPropositional_Int32._MemberValueChanged // (Final|Native|Protected) // @ game+0x60d6ac0
};

// Class GameLogicRuntime.GameLogicPropositional_String
// Size: 0x48 (Inherited: 0x48)
struct UGameLogicPropositional_String : UGameLogicPropositional {

	void _MemberValueChanged(struct FString NewResult); // Function GameLogicRuntime.GameLogicPropositional_String._MemberValueChanged // (Final|Native|Protected) // @ game+0x60d6b70
};

// Class GameLogicRuntime.GameLogicSentence
// Size: 0x48 (Inherited: 0x40)
struct UGameLogicSentence : UGameLogicBoolBase {
	char pad_40[0x8]; // 0x40(0x08)
};

// Class GameLogicRuntime.GameLogicVar_Bitfield
// Size: 0x58 (Inherited: 0x28)
struct UGameLogicVar_Bitfield : UGameLogicBase {
	char pad_28[0x30]; // 0x28(0x30)

	void SetCachedValue(struct FBitfield256 Value); // Function GameLogicRuntime.GameLogicVar_Bitfield.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6140
	struct FBitfield256 GetCachedValue(); // Function GameLogicRuntime.GameLogicVar_Bitfield.GetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5db0
};

// Class GameLogicRuntime.GameLogicVar_Bool
// Size: 0x40 (Inherited: 0x40)
struct UGameLogicVar_Bool : UGameLogicBoolBase {

	void SetCachedValue(bool bValue); // Function GameLogicRuntime.GameLogicVar_Bool.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6220
};

// Class GameLogicRuntime.GameLogicVar_Enum
// Size: 0x40 (Inherited: 0x28)
struct UGameLogicVar_Enum : UGameLogicBase {
	char pad_28[0x18]; // 0x28(0x18)

	void SetCachedValue(char Value); // Function GameLogicRuntime.GameLogicVar_Enum.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d62c0
	char GetCachedValue(); // Function GameLogicRuntime.GameLogicVar_Enum.GetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5df0
};

// Class GameLogicRuntime.GameLogicVar_Float
// Size: 0x40 (Inherited: 0x28)
struct UGameLogicVar_Float : UGameLogicBase {
	char pad_28[0x18]; // 0x28(0x18)

	void Subtract(float Delta); // Function GameLogicRuntime.GameLogicVar_Float.Subtract // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6750
	void SetCachedValue(float Value); // Function GameLogicRuntime.GameLogicVar_Float.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6350
	void Multiply(float Factor); // Function GameLogicRuntime.GameLogicVar_Float.Multiply // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6000
	float GetCachedValue(); // Function GameLogicRuntime.GameLogicVar_Float.GetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x1a7fb70
	void Divide(float Factor); // Function GameLogicRuntime.GameLogicVar_Float.Divide // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5c40
	void Add(float Delta); // Function GameLogicRuntime.GameLogicVar_Float.Add // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5b00
};

// Class GameLogicRuntime.GameLogicVar_Int32
// Size: 0x40 (Inherited: 0x28)
struct UGameLogicVar_Int32 : UGameLogicBase {
	char pad_28[0x18]; // 0x28(0x18)

	void Subtract(int32_t Delta); // Function GameLogicRuntime.GameLogicVar_Int32.Subtract // (Final|Native|Public|BlueprintCallable) // @ game+0x60d67f0
	void SetCachedValue(int32_t Value); // Function GameLogicRuntime.GameLogicVar_Int32.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d63f0
	void Multiply(int32_t Factor); // Function GameLogicRuntime.GameLogicVar_Int32.Multiply // (Final|Native|Public|BlueprintCallable) // @ game+0x60d60a0
	int32_t GetCachedValue(); // Function GameLogicRuntime.GameLogicVar_Int32.GetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x1a7fb70
	void Divide(int32_t Denominator); // Function GameLogicRuntime.GameLogicVar_Int32.Divide // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5d00
	void Add(int32_t Delta); // Function GameLogicRuntime.GameLogicVar_Int32.Add // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5ba0
};

// Class GameLogicRuntime.GameLogicVar_String
// Size: 0x48 (Inherited: 0x28)
struct UGameLogicVar_String : UGameLogicBase {
	char pad_28[0x20]; // 0x28(0x20)

	void SetCachedValue(struct FString Value); // Function GameLogicRuntime.GameLogicVar_String.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6490
	struct FString GetCachedValue(); // Function GameLogicRuntime.GameLogicVar_String.GetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5e10
};

// Class GameLogicRuntime.GameLogicVar_Timer
// Size: 0x60 (Inherited: 0x40)
struct UGameLogicVar_Timer : UGameLogicBoolBase {
	char pad_40[0x20]; // 0x40(0x20)

	void TimerExpired(); // Function GameLogicRuntime.GameLogicVar_Timer.TimerExpired // (Final|Native|Public) // @ game+0x60d6890
	void SetTimerValue(float Value); // Function GameLogicRuntime.GameLogicVar_Timer.SetTimerValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d66d0
	void SetTimerPause(bool bInPaused); // Function GameLogicRuntime.GameLogicVar_Timer.SetTimerPause // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6640
	void SetCachedValue(bool bValue); // Function GameLogicRuntime.GameLogicVar_Timer.SetCachedValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d6220
	bool IsTimerPaused(); // Function GameLogicRuntime.GameLogicVar_Timer.IsTimerPaused // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5fe0
	float GetTimerValue(); // Function GameLogicRuntime.GameLogicVar_Timer.GetTimerValue // (Final|Native|Public|BlueprintCallable) // @ game+0x60d5ed0
};

